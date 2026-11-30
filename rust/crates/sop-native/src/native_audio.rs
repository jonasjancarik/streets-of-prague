//! Application-owned event/lifetime boundary. No sample or movement inference.
use crate::audio;
use sop_app::sound::{DoorSpatial, EarRight, EventStamp, Listener};
use sop_core::{Camera, play::Game};
use std::collections::VecDeque;
const HISTORY: usize = 64;
#[derive(Clone, Copy)]
struct DoorRecord {
    stamp: EventStamp,
    spatial: DoorSpatial,
    result: Option<audio::Submit>,
}
pub struct Events {
    epoch: u32,
    sequence: u64,
    total: u64,
    recent: VecDeque<DoorRecord>,
    pub foreground: Option<audio::ForegroundSubmission>,
}
impl Default for Events {
    fn default() -> Self {
        Self {
            epoch: 1,
            sequence: 0,
            total: 0,
            recent: VecDeque::with_capacity(HISTORY),
            foreground: None,
        }
    }
}
impl Events {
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
        if let Some(sound) = sound {
            sound.begin_epoch(self.epoch());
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
        let q = audio::Sound::foreground_qualification();
        let stats=sound.map(|s|{let e=s.event_stats();let f=s.foreground_stats();serde_json::json!({"oneshot":{"queue_full":e.queue_full,"voice_full":e.voice_full,"stale":e.stale,"duplicate":e.duplicate,"unready":e.unready,"lifecycle_drop":e.lifecycle_drop},"foreground":{"queue_full":f.queue_full,"voice_full":f.voice_full,"invalid":f.invalid,"unsupported":f.unsupported}})});
        serde_json::json!({"device":sound.is_some(),"epoch":self.epoch,"car_key":self.car_key(),"door_events":self.total,"samples":sound.map(|s|s.events.ready()),"foreground_submission":self.foreground.map(|s|format!("{s:?}")),"qualification":{"petrol_direct_bus":q.petrol_direct_bus,"tyre_squeal_capability":q.tyre_squeal,"other_engines":q.other_engines,"anc":q.anc,"duck":q.duck,"global_compressor":q.global_compressor},"stats":stats,"recent":self.recent.iter().map(|r|{
            let recipe=if let Some(audio::Submit::Queued(p))=r.result{Some(serde_json::json!({"offset":p.offset,"duration":p.duration,"rate":p.rate,"gain":p.gain,"pan":p.pan,"lowpass":p.lowpass,"q_db":p.q_db}))}else{None};
            serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"distance":r.spatial.distance,"east":r.spatial.east,"north":r.spatial.north,"right":r.spatial.right.map(|r|[r.x,r.z]),"delivery":r.result.map_or_else(||"no_device".to_owned(),|s|format!("{s:?}")),"recipe":recipe})
        }).collect::<Vec<_>>()})
    }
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
                c.class.body_key(),
                c.variant.as_ref().map(|v| v.id.as_str()),
            ),
            vmax: c.physical_spec.vmax,
            forward_speed: c.forward(),
            speed: c.speed(),
            lateral_slip: (c.vx * c.h.sin() - c.vy * c.h.cos()).abs(),
            two_wheels: false,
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
        assert_eq!(actor.vmax, game.car.physical_spec.vmax);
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
