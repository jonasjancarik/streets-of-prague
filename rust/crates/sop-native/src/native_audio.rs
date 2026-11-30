//! Application-owned event/lifetime boundary. No sample or movement inference.
use crate::audio;
use sop_app::sound::{
    Contact, DoorSpatial, EarRight, EventStamp, FootfallInput, Listener, WalkingGait,
};
use sop_core::{Camera, play::Game};
use std::collections::VecDeque;
const HISTORY: usize = 64;
#[derive(Clone, Copy)]
struct DoorRecord {
    stamp: EventStamp,
    spatial: DoorSpatial,
    result: Option<audio::Submit>,
}
#[derive(Clone, Copy)]
struct FootRecord {
    stamp: EventStamp,
    input: FootfallInput,
    error: Option<sop_world::sound_surface::Error>,
    result: Option<audio::Submit>,
}
pub struct Events {
    epoch: u32,
    sequence: u64,
    total: u64,
    recent: VecDeque<DoorRecord>,
    pub foreground: Option<audio::ForegroundSubmission>,
    surface: Option<Result<sop_world::sound_surface::TyreSurface, sop_world::sound_surface::Error>>,
    surface_t: f64,
    surface_revision: Option<u64>,
    gait: WalkingGait,
    gait_active: bool,
    contacts: u64,
    foot_calls: u64,
    feet: VecDeque<FootRecord>,
    passage: sop_world::sound_surface::PassageCache,
    shelter: Option<f64>,
    shelter_error: Option<sop_world::sound_surface::Error>,
    horn_held: bool,
    horn_calls: u64,
    horn_last: Option<audio::HornSubmission>,
    weather_calls: u64,
    weather_last: Option<audio::WeatherSubmission>,
    weather_error: Option<&'static str>,
}
impl Default for Events {
    fn default() -> Self {
        Self {
            epoch: 1,
            sequence: 0,
            total: 0,
            recent: VecDeque::with_capacity(HISTORY),
            foreground: None,
            surface: None,
            surface_t: 0.,
            surface_revision: None,
            gait: WalkingGait::default(),
            gait_active: false,
            contacts: 0,
            foot_calls: 0,
            feet: VecDeque::with_capacity(HISTORY),
            passage: Default::default(),
            shelter: Some(0.),
            shelter_error: None,
            horn_held: false,
            horn_calls: 0,
            horn_last: None,
            weather_calls: 0,
            weather_last: None,
            weather_error: None,
        }
    }
}
impl Events {
    pub fn shelter(&self) -> Option<f64> {
        self.shelter
    }
    pub fn epoch(&self) -> u64 {
        u64::from(self.epoch)
    }
    /// Fixed foreground slot2, with a genuine host car-lifetime generation.
    pub fn car_key(&self) -> u64 {
        (self.epoch() << 32) | 2
    }
    pub fn reset(&mut self, epoch: u32, sound: Option<&mut audio::Sound>) {
        self.epoch = epoch;
        self.sequence = 0;
        self.recent.clear();
        self.foreground = None;
        self.surface = None;
        self.surface_t = 0.;
        self.surface_revision = None;
        self.gait.reset();
        self.gait_active = false;
        self.feet.clear();
        self.passage.reset();
        self.shelter = Some(0.);
        self.shelter_error = None;
        self.horn_held = false;
        self.horn_last = None;
        self.weather_last = None;
        self.weather_error = None;
        if let Some(sound) = sound {
            sound.begin_epoch(self.epoch());
        }
    }
    pub fn before_walk(&mut self, active: bool) {
        if !active && self.gait_active {
            self.gait.reset();
        }
        self.gait_active = active;
    }
    /// Current owned Weather plus the qualified passage/roof shelter result.
    /// An unavailable shelter is not a dry/open replacement frame.
    pub fn weather(
        &mut self,
        conditions: sop_core::weather::Conditions,
        sound: Option<&mut audio::Sound>,
    ) {
        let frame = match weather_frame(conditions, self.shelter) {
            Ok(frame) => frame,
            Err(error) => {
                self.weather_error = Some(error);
                self.weather_last = None;
                return;
            }
        };
        self.weather_error = None;
        self.weather_last = sound.map(|s| {
            self.weather_calls = self
                .weather_calls
                .checked_add(1)
                .expect("weather audio call count exhausted");
            s.weather(frame)
        });
    }
    pub fn gait_active(&self) -> bool {
        self.gait_active
    }
    pub fn horn_held(&self) -> bool {
        self.horn_held
    }
    pub fn horn(&mut self, on: bool, game: &Game, sound: Option<&mut audio::Sound>) {
        use sop_core::{driving::VehicleKind, two_wheel::Kind};
        // All admitted four-wheel classes are source ordinary cars, not heavies.
        let kind = if game.driving {
            match game.car.kind() {
                VehicleKind::TwoWheel(Kind::Bike) => audio::HornKind::Bike,
                VehicleKind::TwoWheel(Kind::Moto) => audio::HornKind::Moto,
                VehicleKind::FourWheel(_) => audio::HornKind::Car,
            }
        } else {
            audio::HornKind::Car
        };
        self.horn_held = on && game.driving;
        self.horn_calls = self
            .horn_calls
            .checked_add(1)
            .expect("horn input count exhausted");
        self.horn_last = sound.map(|s| s.horn(self.horn_held, kind));
    }
    pub fn gait_motion(&self) -> [f64; 2] {
        [self.gait.rise(), self.gait.sway()]
    }
    pub fn walk_contact(&mut self, dt: f64, metres: f64, airborne: bool) -> Option<Contact> {
        if !self.gait_active {
            return None;
        }
        let contact = self.gait.advance(dt, metres, airborne);
        if contact.is_some() {
            self.contacts = self
                .contacts
                .checked_add(1)
                .expect("gait contact count exhausted");
        }
        contact
    }
    pub fn refresh_shelter(
        &mut self,
        sample: Option<sop_world::sound_surface::PassageSample>,
        passage: impl FnMut(f64, f64) -> Result<bool, sop_world::sound_surface::Error>,
        roof: impl FnMut(f64, f64) -> Result<f64, sop_world::sound_surface::Error>,
    ) {
        if let Some(sample) = sample {
            match self.passage.sample(sample, passage, roof) {
                Ok(value) => {
                    self.shelter = Some(value);
                    self.shelter_error = None;
                }
                Err(error) => {
                    self.shelter = None;
                    self.shelter_error = Some(error);
                }
            }
        } else {
            self.shelter = Some(0.);
            self.shelter_error = None;
        }
    }
    pub fn footfall(
        &mut self,
        kind: Contact,
        footing: Result<sop_world::sound_surface::Footing, sop_world::sound_surface::Error>,
        sound: Option<&mut audio::Sound>,
    ) {
        use sop_app::sound::Footing;
        use sop_world::sound_surface::Footing as WorldFooting;
        let input = FootfallInput {
            kind,
            strength: self.gait.strength,
            footing: footing.ok().map(|f| match f {
                WorldFooting::Hard => Footing::Hard,
                WorldFooting::Grass => Footing::Grass,
                WorldFooting::Gravel => Footing::Gravel,
                WorldFooting::Snow => Footing::Snow,
            }),
            shelter: self.shelter,
            reflections_ready: sound
                .as_ref()
                .is_some_and(|s| s.footfall_reflections_ready()),
        };
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("native audio event sequence exhausted");
        self.foot_calls = self
            .foot_calls
            .checked_add(1)
            .expect("footfall count exhausted");
        let stamp = EventStamp {
            epoch: self.epoch(),
            sequence: self.sequence,
        };
        let result = sound.map(|s| s.footfall(stamp, input));
        if self.feet.len() == HISTORY {
            self.feet.pop_front();
        }
        self.feet.push_back(FootRecord {
            stamp,
            input,
            error: footing.err(),
            result,
        });
    }
    /// Source render-clock material latch: refresh only when occupied and the
    /// timer is strictly negative. Retired receipts invalidate readiness without
    /// inventing a replacement or advancing the source refresh deadline.
    pub fn material(
        &mut self,
        driving: bool,
        dt: f64,
        revision: Option<u64>,
        query: impl FnOnce() -> Result<
            sop_world::sound_surface::TyreSurface,
            sop_world::sound_surface::Error,
        >,
    ) {
        if revision != self.surface_revision {
            self.surface = None;
            self.surface_revision = revision;
        }
        self.surface_t -= dt;
        if driving && self.surface_t < 0. {
            self.surface_t = 0.2;
            self.surface = Some(query());
        }
    }
    pub fn surface(&self) -> Option<audio::Surface> {
        use sop_world::sound_surface::TyreSurface;
        match self.surface? {
            Ok(TyreSurface::Asphalt) => Some(audio::Surface::Asphalt),
            Ok(TyreSurface::Setts) => Some(audio::Surface::Setts),
            Ok(TyreSurface::Pavers) => Some(audio::Surface::Pavers),
            Ok(TyreSurface::Pavement) => Some(audio::Surface::Pavement),
            Err(_) => None,
        }
    }
    pub fn doors(
        &mut self,
        count: u8,
        game: &Game,
        camera: Option<Camera>,
        mut sound: Option<&mut audio::Sound>,
    ) {
        let (east, north) = if game.driving {
            (game.car.x, game.car.y)
        } else {
            (game.walker.x, game.walker.y)
        };
        let right = camera.and_then(|c| {
            let f = glam::DVec3::from(c.target) - glam::DVec3::from(c.eye);
            let r = f.cross(glam::DVec3::from(c.up)).try_normalize()?;
            Some(EarRight { x: r.x, z: r.z })
        });
        let spatial =
            DoorSpatial::from_positions(Listener { east, north, right }, [game.car.x, game.car.y]);
        // swing_doors returns a COUNT, not a bitmask or manufactured door IDs.
        for _ in 0..count {
            self.sequence = self
                .sequence
                .checked_add(1)
                .expect("native audio event sequence exhausted");
            self.total = self
                .total
                .checked_add(1)
                .expect("native audio count exhausted");
            let stamp = EventStamp {
                epoch: self.epoch(),
                sequence: self.sequence,
            };
            let result = sound.as_deref_mut().map(|s| s.door_shut(stamp, spatial));
            if self.recent.len() == HISTORY {
                self.recent.pop_front();
            }
            self.recent.push_back(DoorRecord {
                stamp,
                spatial,
                result,
            });
        }
    }
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let mut value = self.base_status(sound);
        value["horn"] = serde_json::json!({"held":self.horn_held,"calls":self.horn_calls,"last":self.horn_last.map(|v|format!("{v:?}")),"stats":sound.map(|s|{let v=s.horn_stats();serde_json::json!({"queue_full":v.queue_full,"bell_full":v.bell_full,"retired":v.retired})})});
        value["weather"] = serde_json::json!({"calls":self.weather_calls,"last":self.weather_last.map(|v|format!("{v:?}")),"input_error":self.weather_error,"stats":sound.map(|s|{let v=s.weather_stats();serde_json::json!({"queue_full":v.queue_full,"thunder_full":v.thunder_full,"invalid":v.invalid,"retired":v.retired})})});
        value["mix"]=sound.map(|s|{let m=s.mix_stats();serde_json::json!({"queue_full":m.queue_full,"stale":m.stale,"duplicate":m.duplicate,"ducked":m.ducked,"duck_guard":m.duck_guard})}).into();
        value["feet"] = serde_json::json!({"active":self.gait_active,"contacts":self.contacts,"calls":self.foot_calls,"phase":self.gait.phase,"strength":self.gait.strength,"landing":self.gait.landing,"shelter":self.shelter,"shelter_error":self.shelter_error.map(|e|format!("{e:?}")),"recent":self.feet.iter().map(|r|serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"kind":match r.input.kind{Contact::Step=>"step",Contact::Land=>"land"},"strength":r.input.strength,"footing":r.input.footing,"world_error":r.error.map(|e|format!("{e:?}")),"shelter":r.input.shelter,"delivery":r.result.map_or_else(||"no_device".to_owned(),|s|format!("{s:?}"))})).collect::<Vec<_>>()});
        value
    }
    fn base_status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let q = audio::Sound::foreground_qualification();
        let stats=sound.map(|s|{let e=s.event_stats();let f=s.foreground_stats();serde_json::json!({"oneshot":{"queue_full":e.queue_full,"voice_full":e.voice_full,"stale":e.stale,"duplicate":e.duplicate,"unready":e.unready,"lifecycle_drop":e.lifecycle_drop},"foreground":{"queue_full":f.queue_full,"voice_full":f.voice_full,"invalid":f.invalid,"unsupported":f.unsupported}})});
        let material = serde_json::json!({"surface":self.surface.and_then(Result::ok),"error":self.surface.and_then(Result::err).map(|e|format!("{e:?}")),"refresh_in":self.surface_t,"revision":self.surface_revision});
        serde_json::json!({"device":sound.is_some(),"epoch":self.epoch,"car_key":self.car_key(),"door_events":self.total,"material":material,"samples":sound.map(|s|s.events.ready()),"foreground_submission":self.foreground.map(|s|format!("{s:?}")),"qualification":{"petrol_direct_bus":q.petrol_direct_bus,"tyre_squeal_capability":q.tyre_squeal,"other_engines":q.other_engines,"anc":q.anc,"duck":q.duck,"global_compressor":q.global_compressor},"stats":stats,"recent":self.recent.iter().map(|r|{
            let recipe=if let Some(audio::Submit::Queued(p))=r.result{Some(serde_json::json!({"offset":p.offset,"duration":p.duration,"rate":p.rate,"gain":p.gain,"pan":p.pan,"lowpass":p.lowpass,"q_db":p.q_db}))}else{None};
            serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"distance":r.spatial.distance,"east":r.spatial.east,"north":r.spatial.north,"right":r.spatial.right.map(|r|[r.x,r.z]),"delivery":r.result.map_or_else(||"no_device".to_owned(),|s|format!("{s:?}")),"recipe":recipe})
        }).collect::<Vec<_>>()})
    }
}

fn weather_frame(
    conditions: sop_core::weather::Conditions,
    shelter: Option<f64>,
) -> Result<audio::WeatherFrame, &'static str> {
    let shelter = shelter.ok_or("source shelter inputs are unavailable")?;
    // Source's counter is a JavaScript Number. Do not silently round a foreign
    // integer snapshot before scheduling an audible strike transition.
    if conditions.strikes > (1u64 << 53) - 1 {
        return Err("source strike counter exceeds exact Number range");
    }
    Ok(audio::WeatherFrame {
        rain: conditions.rain,
        snow: conditions.snow,
        shelter,
        strikes: Some(conditions.strikes as f64),
    })
}

pub fn foreground(
    game: &Game,
    input: sop_core::driving::Controls,
    key: u64,
    dt: f64,
) -> audio::ForegroundFrame {
    let c = &game.car;
    audio::ForegroundFrame {
        source_dt: dt.clamp(0., 0.05),
        actor: game.driving.then(|| audio::ForegroundCar {
            key,
            kind: audio::engine_kind(
                c.logical_key(),
                c.four_wheel()
                    .and_then(|s| s.variant.as_ref())
                    .map(|v| v.id.as_str()),
            ),
            vmax: c.vmax(),
            forward_speed: c.forward(),
            speed: c.speed(),
            lateral_slip: (c.vx * c.h.sin() - c.vy * c.h.cos()).abs(),
            two_wheels: c.two_wheel().is_some(),
        }),
        throttle: input.throttle,
        // A real source surface query is required; source fallback asphalt is
        // not evidence that the native selected-level road input is ready.
        surface: None,
        wet: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weather_uses_owned_conditions_and_never_fabricates_unavailable_shelter_or_strikes() {
        let mut events = Events::default();
        let clear = sop_core::weather::Conditions::default();
        events.weather(clear, None);
        assert!(events.weather_error.is_none());
        assert_eq!(events.weather_calls, 0); // No device is not a queued callback.
        events.shelter = None;
        events.weather(clear, None);
        assert_eq!(
            events.weather_error,
            Some("source shelter inputs are unavailable")
        );
        assert!(events.weather_last.is_none());
        let real = sop_core::weather::Conditions {
            rain: 0.72,
            snow: 0.13,
            strikes: 19,
            ..Default::default()
        };
        let frame = weather_frame(real, Some(0.42)).unwrap();
        assert_eq!(
            (frame.rain, frame.snow, frame.shelter, frame.strikes),
            (0.72, 0.13, 0.42, Some(19.))
        );
        assert!(
            weather_frame(
                sop_core::weather::Conditions {
                    strikes: 1u64 << 53,
                    ..real
                },
                Some(0.)
            )
            .is_err()
        );
        events.reset(2, None);
        assert!(events.weather_error.is_none());
        assert!(weather_frame(clear, events.shelter).is_ok());
    }
    #[test]
    fn contact_delivery_uses_previous_shelter_and_shared_ordered_event_stamps() {
        use sop_world::sound_surface::{Error, Footing, Missing, PassageSample};
        let mut events = Events::default();
        let game = Game::default();
        events.doors(1, &game, None, None);
        events.before_walk(true);
        let mut contacts = 0;
        for _ in 0..20 {
            if let Some(kind) = events.walk_contact(0.05, 0.3, false) {
                events.footfall(kind, Ok(Footing::Hard), None);
                contacts += 1;
            }
        }
        assert!(contacts > 0);
        assert_eq!(events.foot_calls, contacts);
        assert_eq!(events.feet[0].stamp.sequence, 2);
        assert_eq!(events.feet[0].input.shelter, Some(0.));
        events.refresh_shelter(
            Some(PassageSample {
                x: 0.,
                y: 0.,
                mesh_y: 0.,
                joined: 1,
            }),
            |_, _| Ok(true),
            |_, _| Err(Error::Missing(Missing::RoofCoverage)),
        );
        events.footfall(Contact::Land, Ok(Footing::Hard), None);
        assert_eq!(events.feet.back().unwrap().input.shelter, None);
        events.refresh_shelter(
            None,
            |_, _| panic!("outside FPV must not query passages"),
            |_, _| panic!("outside FPV must not query roofs"),
        );
        for _ in 0..80 {
            events.footfall(
                Contact::Step,
                Err(Error::Missing(Missing::Preparation)),
                None,
            );
        }
        assert_eq!(events.feet.len(), HISTORY);
        assert_eq!(
            events.feet.back().unwrap().error,
            Some(Error::Missing(Missing::Preparation))
        );
        events.before_walk(false);
        assert!(!events.gait_active());
        assert_eq!(events.gait.phase, 0.);
        assert!(events.walk_contact(0.05, 1., false).is_none());
        let total = events.foot_calls;
        events.reset(2, None);
        assert!(events.feet.is_empty());
        assert_eq!(events.foot_calls, total);
        assert_eq!(events.shelter, Some(0.));
        events.footfall(Contact::Step, Ok(Footing::Grass), None);
        assert_eq!(
            events.feet[0].stamp,
            EventStamp {
                epoch: 2,
                sequence: 1
            }
        );
    }
    #[test]
    fn actual_source_material_clock_and_revision_readiness_are_separate() {
        use sop_world::sound_surface::{Error, Missing, TyreSurface};
        let data: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/nearby.json")).unwrap();
        let mut events = Events::default();
        for f in data["material_clock"].as_array().unwrap() {
            let mut queried = 0;
            events.material(
                f["occupied"].as_bool().unwrap(),
                f["dt"].as_f64().unwrap(),
                Some(1),
                || {
                    queried += 1;
                    Ok(TyreSurface::Setts)
                },
            );
            assert_eq!(queried, f["queried"].as_u64().unwrap());
            assert!((events.surface_t - f["timer"].as_f64().unwrap()).abs() < 1e-12);
            if queried > 0 {
                assert_eq!(events.surface(), Some(audio::Surface::Setts));
            }
        }
        // A receipt change invalidates the value immediately, but must not
        // trigger an early source material refresh or a fake asphalt fallback.
        events.material(true, 0.01, Some(1), || Ok(TyreSurface::Setts));
        let before = events.surface_t;
        let mut queried = false;
        events.material(true, 0., Some(2), || {
            queried = true;
            Ok(TyreSurface::Setts)
        });
        assert!(!queried);
        assert_eq!(events.surface_t, before);
        assert_eq!(events.surface(), None);
        events.material(true, 0.05, Some(2), || {
            Err(Error::Missing(Missing::GraphCoverage))
        });
        assert_eq!(events.surface(), None);
        events.reset(2, None);
        assert_eq!(events.surface_t, 0.);
        assert_eq!(events.surface(), None);
    }
    #[test]
    fn shut_count_is_not_a_mask_and_listener_is_actor_not_camera_eye() {
        let mut game = Game::default();
        game.walker.x = 1.;
        game.walker.y = 2.;
        game.car.x = 4.;
        game.car.y = 6.;
        let camera = Camera {
            eye: [10., 3., 20.],
            target: [10., 3., -20.],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.1,
        };
        let mut events = Events::default();
        events.doors(3, &game, Some(camera), None);
        assert_eq!(events.total, 3);
        assert_eq!(events.recent.len(), 3);
        for (i, r) in events.recent.iter().enumerate() {
            assert_eq!(r.stamp.sequence, i as u64 + 1);
            assert_eq!(r.spatial.distance, 5.);
            assert_eq!(r.spatial.east, 3.);
            assert_eq!(r.spatial.north, 4.);
            assert_eq!(r.spatial.right, Some(EarRight { x: 1., z: 0. }));
        }
        for _ in 0..40 {
            events.doors(4, &game, Some(camera), None);
        }
        assert_eq!(events.recent.len(), HISTORY);
        assert_eq!(events.recent.back().unwrap().stamp.sequence, 163);
        let old_key = events.car_key();
        events.reset(2, None);
        assert_ne!(events.car_key(), old_key);
        assert!(events.recent.is_empty());
        events.doors(1, &game, Some(camera), None);
        assert_eq!(
            events.recent[0].stamp,
            EventStamp {
                epoch: 2,
                sequence: 1
            }
        );
    }
    #[test]
    fn foreground_copies_actual_car_motion_and_does_not_invent_road_material() {
        let mut game = Game::default();
        game.driving = true;
        game.car.h = 0.;
        game.car.vx = 5.;
        game.car.vy = 3.;
        let f = foreground(
            &game,
            sop_core::driving::Controls {
                throttle: -0.7,
                ..Default::default()
            },
            42,
            1. / 60.,
        );
        let actor = f.actor.unwrap();
        assert_eq!(actor.key, 42);
        assert_eq!(actor.forward_speed, 5.);
        assert_eq!(actor.lateral_slip, 3.);
        assert_eq!(actor.vmax, game.car.vmax());
        assert_eq!(f.surface, None);
        assert_eq!(f.wet, None);
        assert_eq!(f.throttle, -0.7);
        game.driving = false;
        assert!(
            foreground(&game, Default::default(), 42, 0.)
                .actor
                .is_none()
        );
    }
}
