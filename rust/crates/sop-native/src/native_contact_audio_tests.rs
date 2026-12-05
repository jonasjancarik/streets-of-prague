use super::super::native_motion::{
    Candidates, ContactEvent, Error, Key, Limits, NativeMotion, TrafficAccess,
};
use super::State;
use crate::audio;
use sop_app::sound::{EventStamp, Gate};
use sop_core::{
    city_identity::{CityActorId, CityIds},
    driving::Car,
    network::DriveGraph,
    play::{Game, Ground},
    traffic::{CityVehicle, SpawnKind, SpawnOutcome, SpawnSampler, Traffic, TrafficLimits},
};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Host {
    traffic: Traffic,
    id: CityActorId,
}
impl TrafficAccess for Host {
    fn candidates(&self, _: [f64; 2], _: f64, out: &mut Candidates) -> Result<(), Error> {
        out.push(Key::City(self.id))
    }
    fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.traffic
            .agents()
            .iter()
            .map(|a| a.vehicle())
            .find(|v| v.id() == id)
    }
    fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.traffic.vehicle_mut(id)
    }
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle> {
        self.traffic.detach(id)
    }
}
fn actual_contacts(speed: f64) -> (NativeMotion, Game, CityIds, CityActorId) {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let mut traffic = Traffic::new(
        &graph,
        ids.clone(),
        TrafficLimits {
            agents: 8,
            ..Default::default()
        },
    )
    .unwrap();
    let sampler = SpawnSampler::new(
        &graph,
        vec![graph.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(id) = traffic
        .spawn(
            &graph,
            &sampler,
            &mut || 0.5,
            &mut |_, _, _| true,
            &mut |_| true,
        )
        .unwrap()
    else {
        panic!()
    };
    let car = &mut traffic.vehicle_mut(id).unwrap().car;
    car.x = 3.3;
    car.y = 0.3;
    car.h = 0.;
    car.vx = 0.;
    car.vy = 0.;
    car.w = 0.;
    let support = &mut traffic.vehicle_mut(id).unwrap().support;
    support.height = Some(0.);
    support.level = Some(0);
    let mut host = Host { traffic, id };
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::new(0., 0., 0.);
    game.car.vx = speed;
    game.car_support.height = Some(0.);
    let mut motion = NativeMotion::with_graph(Limits {
        loose: 8,
        slots: 8,
        ..Default::default()
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    motion.advance_loose(&Flat, 1. / 60., false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert_eq!(motion.events().len(), 1);
    (motion, game, ids, id)
}
const FOREGROUND: u64 = (1 << 32) | 2;
fn listener(game: &Game) -> audio::PassingListener {
    audio::PassingListener {
        x: game.car.x,
        y: game.car.y,
        occupied: Some(audio::PassingOccupied {
            key: FOREGROUND,
            vx: game.car.vx,
            vy: game.car.vy,
        }),
        right: None,
    }
}
fn stamp(sequence: u64) -> EventStamp {
    EventStamp { epoch: 1, sequence }
}
fn sound() -> (audio::Sound, audio::Voice) {
    let (s, v) = audio::traffic_test_support::context();
    s.sync_source_state(
        Gate {
            running: true,
            on: true,
            playing: false,
        },
        false,
    );
    (s, v)
}
fn rms(voice: &mut audio::Voice, frames: usize) -> f64 {
    let mut e = 0.;
    for _ in 0..frames * 2 {
        let x = voice.next().unwrap();
        assert!(x.is_finite());
        e += f64::from(x).powi(2)
    }
    (e / (frames * 2) as f64).sqrt()
}
#[test]
fn contacts_actual_same_lease_motion_event_maps_exact_source_data_and_is_audible() {
    let (motion, game, ids, id) = actual_contacts(16.);
    let e = motion.events()[0];
    assert!(e.crash);
    assert!(ids.is_live(id));
    let (mut sound, mut voice) = sound();
    let mut state = State::default();
    let r = state.consume_contacts(
        stamp(1),
        motion.events(),
        FOREGROUND,
        listener(&game),
        Some(&mut sound),
    );
    assert_eq!(
        (r.observed, r.queued, r.procedural, r.rejected),
        (1, 1, 1, 0)
    );
    let i = state.last_input().unwrap();
    assert_eq!(i.a, FOREGROUND);
    assert_eq!(i.b, Some(id.encoded()));
    assert_eq!([i.x, i.y], e.contact.point);
    assert_eq!(i.speed, e.contact.hit);
    assert_eq!(i.mass, e.mass);
    assert_eq!(i.kind, audio::CrashKind::Car);
    assert!(rms(&mut voice, 8820) > 1e-4);
    assert_eq!(state.status(Some(&sound))["total"]["queued"], 1);
}
#[test]
fn contacts_missing_device_hold_and_source_cooldown_are_once_consumed_without_motion_retry() {
    let (motion, game, ids, id) = actual_contacts(16.);
    let mut state = State::default();
    assert_eq!(
        state
            .consume_contacts(stamp(1), motion.events(), FOREGROUND, listener(&game), None)
            .no_device,
        1
    );
    let (mut sound, _voice) = sound();
    let rng = audio::traffic_test_support::random(&sound);
    assert!(
        state
            .consume_contacts(
                stamp(1),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .duplicate
    );
    assert_eq!(audio::traffic_test_support::random(&sound), rng);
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
            .consume_contacts(
                stamp(2),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .suppressed,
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
            .consume_contacts(
                stamp(2),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .duplicate
    );
    assert_eq!(
        state
            .consume_contacts(
                stamp(3),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .queued,
        1
    );
    assert_eq!(
        state
            .consume_contacts(
                stamp(4),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .suppressed,
        1
    );
    assert!(ids.is_live(id));
    assert_eq!(motion.events().len(), 1);
}
#[test]
fn contacts_actual_low_closing_is_silent_and_admitted_callback_transport_has_no_heap_work() {
    let (low, game, _ids, _id) = actual_contacts(0.5);
    assert!(!low.events()[0].crash);
    let mut state = State::default();
    let (mut sound, mut voice) = sound();
    let rng = audio::traffic_test_support::random(&sound);
    assert_eq!(
        state
            .consume_contacts(
                stamp(1),
                low.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .skipped,
        1
    );
    assert_eq!(audio::traffic_test_support::random(&sound), rng);
    let (motion, game, _ids, _id) = actual_contacts(16.);
    audio::traffic_test_support::audit_allocations(|| {
        assert_eq!(
            state
                .consume_contacts(
                    stamp(2),
                    motion.events(),
                    FOREGROUND,
                    listener(&game),
                    Some(&mut sound)
                )
                .queued,
            1
        );
        assert!(rms(&mut voice, 4410) > 1e-4);
    });
    let events = vec![
        ContactEvent {
            crash: false,
            ..motion.events()[0]
        };
        4097
    ];
    assert!(
        state
            .consume_contacts(
                stamp(3),
                &events,
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .refused
    );
    assert!(
        state
            .consume_contacts(
                stamp(3),
                motion.events(),
                FOREGROUND,
                listener(&game),
                Some(&mut sound)
            )
            .duplicate
    );
}
