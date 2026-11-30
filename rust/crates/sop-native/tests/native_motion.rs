#[path = "../src/native_motion.rs"]
mod native_motion;
use native_motion::*;
use sop_core::{
    city_identity::{CityActorId, CityIds},
    driving::{Car, Controls},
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
struct TrafficHost {
    traffic: Traffic,
    order: Vec<Key>,
}
impl TrafficAccess for TrafficHost {
    fn candidates(&self, _: [f64; 2], _: f64, out: &mut Candidates) -> Result<(), Error> {
        for &key in &self.order {
            out.push(key)?;
        }
        Ok(())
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
fn fixture() -> serde_json::Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap()
}
fn setup() -> (
    DriveGraph,
    sop_core::network::DriveBatch,
    CityIds,
    TrafficHost,
    CityActorId,
) {
    let mut g = DriveGraph::default();
    let batch = g
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(g.budget(), 8).unwrap();
    let mut traffic = Traffic::new(
        &g,
        ids.clone(),
        TrafficLimits {
            agents: 8,
            ..Default::default()
        },
    )
    .unwrap();
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(id) = traffic
        .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
            true
        })
        .unwrap()
    else {
        panic!("source hatch spawn")
    };
    let car = &mut traffic.vehicle_mut(id).unwrap().car;
    car.x = 3.3;
    car.y = 0.3;
    car.h = 0.;
    car.vx = 0.;
    car.vy = 0.;
    car.w = 0.;
    (
        g,
        batch,
        ids,
        TrafficHost {
            traffic,
            order: vec![Key::City(id), Key::Foreground, Key::City(id)],
        },
        id,
    )
}
fn player(speed: f64) -> Game {
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::new(0., 0., 0.);
    game.car.vx = speed;
    game.car_support.height = Some(0.);
    game
}
#[test]
fn shunt_moves_one_real_lease_to_source_coast_on_next_step() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut motion = NativeMotion::new(Limits {
        slots: 8,
        loose: 8,
        ..Default::default()
    })
    .unwrap();
    let mut game = player(16.);
    let paint = host.vehicle(id).unwrap().paint().to_owned();
    let body = host.vehicle(id).unwrap().car.body_key();
    assert_eq!(ids.available(), 7);
    assert!(motion.ready(&Flat, 1. / 60.));
    motion.advance_loose(&Flat, 1. / 60., false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert!(host.traffic.agents().is_empty());
    assert_eq!(motion.loose().len(), 1);
    let loose = motion.loose()[0].vehicle();
    assert_eq!(loose.id(), id);
    assert_eq!(loose.paint(), paint);
    assert_eq!(loose.car.body_key(), body);
    assert!(ids.is_live(id));
    assert_eq!(ids.available(), 7);
    assert!(loose.car.physical.is_none());
    assert!(loose.car.vx > 0.);
    assert!(game.car.vx < 16.);
    assert!(game.car.damage > 0.);
    assert!(loose.car.damage > 0.);
    let events = motion.events();
    assert_eq!(events.len(), 1);
    let e = events[0];
    assert_eq!(e.a, Key::Foreground);
    assert_eq!(e.b, Key::City(id));
    assert_eq!(e.detached, Some(id));
    assert!(e.crash);
    assert!(e.mass >= game.car.mass());
    assert!(e.contact.hit > 8.);
    assert_eq!(
        motion.counters().moved,
        0,
        "new shunt starts next source mover phase"
    );
    assert!(!motion.loose()[0].settled());
    let x = loose.car.x;
    let scratch = motion.scratch_bytes();
    motion.advance_loose(&Flat, 1. / 60., false).unwrap();
    assert!(motion.loose()[0].vehicle().car.x > x);
    assert_eq!(motion.counters().moved, 1);
    game.paused = true;
    let before = motion.loose()[0].vehicle().car.x;
    assert!(!motion.advance_loose(&Flat, 1. / 60., true).unwrap());
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert_eq!(motion.loose()[0].vehicle().car.x, before);
    game.paused = false;
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert_eq!(motion.scratch_bytes(), scratch);
    // A simulated GPU resource rebuild owns no CityVehicle/ActorLease and cannot
    // change its ID. Only dropping its actual CPU owner retires the actor.
    assert!(ids.is_live(id));
    drop(motion);
    assert!(!ids.is_live(id));
    assert_eq!(ids.available(), 8);
}
#[test]
fn low_closing_nudges_traffic_without_detach_or_constructor() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut motion = NativeMotion::new(Limits::default()).unwrap();
    let mut game = player(2.);
    let pose = [
        host.vehicle(id).unwrap().car.x,
        host.vehicle(id).unwrap().car.y,
    ];
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert!(motion.loose().is_empty());
    assert_eq!(host.traffic.agents().len(), 1);
    assert!(ids.is_live(id));
    assert_eq!(host.vehicle(id).unwrap().car.vx, 0.);
    assert_eq!(
        [
            host.vehicle(id).unwrap().car.x,
            host.vehicle(id).unwrap().car.y
        ],
        pose
    );
    assert_eq!(motion.events().len(), 1);
    assert!(motion.events()[0].detached.is_none());
    assert!(motion.events()[0].contact.hit > 0.);
}
#[test]
fn height_separation_and_capacity_failure_preserve_identity_and_latch_partial_frame() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut game = player(16.);
    host.vehicle_mut(id).unwrap().support.height = Some(4.);
    let mut motion = NativeMotion::new(Limits::default()).unwrap();
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert!(motion.events().is_empty());
    assert!(motion.loose().is_empty());
    host.vehicle_mut(id).unwrap().support.height = Some(0.);
    let mut limited = NativeMotion::new(Limits {
        loose: 0,
        ..Default::default()
    })
    .unwrap();
    limited.advance_loose(&Flat, 0.01, false).unwrap();
    assert_eq!(
        limited.collide(&mut game, &mut host, &Flat),
        Err(Error::Limit)
    );
    assert_eq!(limited.fatal(), Some(Error::Limit));
    assert!(ids.is_live(id));
    assert_eq!(host.traffic.agents().len(), 1);
    assert_eq!(limited.advance_loose(&Flat, 0.01, false), Err(Error::Limit));
    assert_eq!(host.vehicle(id).unwrap().car.vx, 0.);
}
#[test]
fn map_coast_uses_same_native_helper_and_solver_stays_owned() {
    let (_g, _batch, _ids, mut host, id) = setup();
    let mut game = player(16.);
    game.car.velocity(Controls::default(), &Flat, 0.01).unwrap();
    game.car.vx = 16.;
    let mut motion = NativeMotion::new(Limits::default()).unwrap();
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert!(game.car.physical.is_some());
    assert!(motion.loose()[0].vehicle().car.physical.is_none());
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert_eq!(
        motion.collide(&mut game, &mut host, &Flat),
        Err(Error::Sequence)
    );
}
#[test]
fn loose_streaming_hold_keeps_current_body_and_does_not_poison_owner() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut game = player(16.);
    let mut motion = NativeMotion::new(Limits::default()).unwrap();
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    let before = serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap();
    struct Missing;
    impl Ground for Missing {
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("missing tile cannot invent loose floor")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("missing tile cannot be clear")
        }
    }
    assert!(!motion.ready(&Missing, 0.01));
    assert_eq!(
        motion.advance_loose(&Missing, 0.01, false),
        Err(Error::Unready)
    );
    assert!(motion.fatal().is_none());
    assert_eq!(
        before,
        serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap()
    );
    assert!(ids.is_live(id));
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
}
