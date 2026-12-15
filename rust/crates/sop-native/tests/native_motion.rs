#[path = "../src/native_motion.rs"]
#[allow(dead_code, reason = "Focused movement carrier; responder retirement APIs are exercised by the combined bridge/police carriers")]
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
#[test]
fn actual_source_frame_survives_contacts_but_never_authorizes_zero_or_foreign_steps() {
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    assert!(motion.retain_source_frame(1).is_err());
    assert!(!motion.advance_loose_guarded(&Flat, 0., false).unwrap());
    assert!(motion.retain_source_frame(1).is_err());
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let mut traffic = TrafficHost {
        retired: None,
        traffic: Traffic::new(&graph, ids, Default::default()).unwrap(),
        order: Vec::new(),
        standing: Vec::new(),
    };
    let mut game = Game::default();
    assert!(motion.advance_loose_guarded(&Flat, 1. / 60., false).unwrap());
    let frame = motion.retain_source_frame(1).unwrap();
    let stamp = motion.source_frame_stamp().unwrap();
    assert!(motion.completed_source_frame(&frame, 1).is_err(), "late consumer before real contacts");
    motion.collide(&mut game, &mut traffic, &Flat).unwrap();
    assert_eq!(motion.source_frame_stamp(), None, "pre-snapshot accessor is intentionally closed");
    assert!(motion.completed_source_frame(&frame, 1).is_err(), "standing pass is still pending");
    motion.collide_standing(&mut game, &mut traffic, &Flat).unwrap();
    // Same non-Clone token is moved through the held tail; a view/recovery's
    // zero-dt work cannot fabricate a new Source frame or erase the real one.
    let mut held = Some(frame);
    assert!(!motion.advance_loose_guarded(&Flat, 0., false).unwrap());
    assert!(motion.retain_source_frame(1).is_err());
    let frame = held.take().unwrap();
    assert_eq!(motion.completed_source_frame(&frame, 1).unwrap(), stamp);
    assert!(motion.completed_source_frame(&frame, 2).is_err());
    let mut foreign = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    foreign.advance_loose_guarded(&Flat, 1. / 60., false).unwrap();
    foreign.finish_frame_without_contacts().unwrap();
    assert!(foreign.completed_source_frame(&frame, 1).is_err());
    assert_eq!(motion.collide(&mut game, &mut traffic, &Flat), Err(Error::Sequence));
    motion.advance_loose_guarded(&Flat, 1. / 60., false).unwrap();
    motion.finish_frame_without_contacts().unwrap();
    assert!(motion.completed_source_frame(&frame, 1).is_err(), "old frame cannot authorize a later Fires tick");
    eprintln!("actual Source-frame token={}B optional={}B; one real car+standing pass, zero-dt/foreign/stale refusal PASS", std::mem::size_of_val(&frame), std::mem::size_of::<Option<SourceFrame>>());
}
struct TrafficHost {
    retired:Option<CityActorId>,
    traffic: Traffic,
    order: Vec<Key>,
    standing: Vec<StandingCircle>,
}
impl StandingTrafficAccess for TrafficHost {
    fn traffic_actors(&self, out: &mut Candidates) -> Result<(), Error> {
        for a in self.traffic.agents() {
            out.push(Key::City(a.vehicle().id()))?;
        }
        Ok(())
    }
    fn resting_circles(&self, _: [f64; 2], _: f64, out: &mut StandingCircles) -> Result<(), Error> {
        for &circle in &self.standing {
            out.push(circle)?;
        }
        Ok(())
    }
}
impl TrafficAccess for TrafficHost {
    fn retired_before_contacts(&self,id:CityActorId)->bool{self.retired==Some(id)}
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
    let support = &mut traffic.vehicle_mut(id).unwrap().support;
    support.height = Some(0.);
    support.level = Some(0);
    (
        g,
        batch,
        ids,
        TrafficHost {
            retired:None,
            traffic,
            order: vec![Key::City(id), Key::Foreground, Key::City(id)],
            standing: Vec::new(),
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
fn actual_pair_callbacks_release_before_resolution_and_low_contact_after_resolution() {
    for speed in [10.,2.] {
        let (_graph,_batch,ids,mut traffic,id)=setup();
        let mut game=player(speed);
        let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
        let before=game.car.vx;
        let mut phases=Vec::new();
        motion.collide_owned_without_cycles_with_contacts(&mut game,&mut traffic,&Flat,&mut|motion,host,traffic,notice|{
            assert_eq!(notice.a,Key::Foreground);assert_eq!(notice.b,Key::City(id));
            assert!(ids.is_live(id));
            match notice.phase {
                PairPhase::Preflight=>{assert!(traffic.vehicle(id).is_some());assert!(motion.vehicle(id).is_none());assert_eq!(host.car.vx,before);},
                PairPhase::Released=>{assert!(notice.shunted);assert!(traffic.vehicle(id).is_none());let body=motion.vehicle(id).unwrap();assert_eq!(body.id(),id);assert_eq!(body.car.damage,0.);assert_eq!(host.car.vx,before);},
                PairPhase::Resolved=>{assert!(!notice.shunted);assert!(traffic.vehicle(id).is_some());assert!(motion.vehicle(id).is_none());assert!(host.car.vx<before);},
            }
            phases.push(notice.phase);Ok(())
        }).unwrap();
        assert_eq!(phases,vec![PairPhase::Preflight,if speed>3.5{PairPhase::Released}else{PairPhase::Resolved}]);
        assert!(game.car.vx<before);
    }
    let (_graph,_batch,ids,mut traffic,id)=setup();let mut game=player(10.);let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    let before=serde_json::to_value(&traffic.vehicle(id).unwrap().car).unwrap();
    assert_eq!(motion.collide_owned_without_cycles_with_contacts(&mut game,&mut traffic,&Flat,&mut|_,_,_,notice|{assert_eq!(notice.phase,PairPhase::Preflight);Err(Error::ContactCallback)}),Err(Error::ContactCallback));
    assert_eq!(serde_json::to_value(&traffic.vehicle(id).unwrap().car).unwrap(),before);
    assert!(motion.vehicle(id).is_none());assert!(ids.is_live(id));assert_eq!(motion.fatal(),Some(Error::ContactCallback));
}
#[test]
fn shunt_moves_one_real_lease_to_source_coast_on_next_step() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut motion = NativeMotion::with_graph(Limits {
        slots: 8,
        loose: 8,
        ..Default::default()
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    let mut game = player(16.);
    let paint = host.vehicle(id).unwrap().paint().to_owned();
    let body = host.vehicle(id).unwrap().car.body_key();
    assert_eq!(ids.available(), 7);
    assert!(motion.ready(&Flat, 1. / 60.));
    motion.advance_loose(&Flat, 1. / 60., false).unwrap();
    assert!(motion.frame_pending());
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
    assert!(!motion.loose()[0].active_this_step());
    let x = loose.car.x;
    let scratch = motion.scratch_bytes();
    motion.advance_loose(&Flat, 1. / 60., false).unwrap();
    assert!(motion.loose()[0].vehicle().car.x > x);
    assert_eq!(motion.counters().moved, 1);
    assert!(motion.loose()[0].active_this_step());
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
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.advance_loose(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert!(motion.events().is_empty());
    assert!(motion.loose().is_empty());
    host.vehicle_mut(id).unwrap().support.height = Some(0.);
    let mut limited = NativeMotion::with_graph(Limits {
        loose: 0,
        ..Default::default()
    }, &sop_core::network::GraphBudget::new(Default::default()))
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
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
#[test]
fn guarded_edge_hold_is_local_remains_a_real_collider_and_resumes_without_new_ids() {
    use std::cell::RefCell;
    let (g, _batch, ids, mut host, first) = setup();
    host.vehicle_mut(first).unwrap().car.spin = 0.3;
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut game = player(16.);
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    // A second actual source constructor/lease, not a cloned loose body.
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(second) = host
        .traffic
        .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
            true
        })
        .unwrap()
    else {
        panic!("source second hatch spawn")
    };
    let vehicle = host.vehicle_mut(second).unwrap();
    vehicle.car.x = -36.7;
    vehicle.car.y = 0.3;
    vehicle.car.h = 0.;
    vehicle.support.height = Some(0.);
    vehicle.support.level = Some(0);
    game = player(16.);
    game.car.x = -40.;
    host.order = vec![Key::City(first), Key::City(second), Key::Foreground];
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert_eq!(motion.loose().len(), 2);
    assert_eq!(ids.available(), 6);
    let first_before = &motion.loose()[0];
    let first_pose = [
        first_before.vehicle().car.x,
        first_before.vehicle().car.y,
        first_before.vehicle().car.h,
    ];
    let first_support = serde_json::to_value(&first_before.vehicle().support).unwrap();
    let spin = first_before.vehicle().car.spin;
    let retained = first_before
        .retained_transform()
        .unwrap()
        .render_matrix_f64();
    let second_x = motion.loose()[1].vehicle().car.x;
    struct Edge(RefCell<Vec<[f64; 2]>>);
    impl Ground for Edge {
        fn ready(&self, x: f64, _: f64) -> bool {
            x < 10.
        }
        fn height(&self, x: f64, y: f64) -> f64 {
            assert!(x < 10., "unavailable floor sampled");
            self.0.borrow_mut().push([x, y]);
            0.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x < 10., "unavailable collision sampled");
            false
        }
    }
    let edge = Edge(RefCell::new(Vec::new()));
    assert!(!motion.ready(&edge, 0.01), "strict API remains available");
    let elapsed = game.elapsed;
    game.tick(&edge, Controls::default(), 0.01);
    assert!(
        game.elapsed > elapsed,
        "foreground own footprint remains ready"
    );
    motion.advance_loose_guarded(&edge, 0.01, false).unwrap();
    assert_eq!(motion.counters().held, 1);
    assert_eq!(motion.counters().moved, 1);
    let held = &motion.loose()[0];
    assert!(held.held());
    assert_eq!(
        held.hold_reason(),
        Some(HoldReason::MotionFootprintUnavailable)
    );
    assert_eq!(
        [
            held.vehicle().car.x,
            held.vehicle().car.y,
            held.vehicle().car.h
        ],
        first_pose
    );
    assert_eq!(
        [
            held.vehicle().car.vx,
            held.vehicle().car.vy,
            held.vehicle().car.w
        ],
        [0.; 3]
    );
    assert_eq!(
        serde_json::to_value(&held.vehicle().support).unwrap(),
        first_support
    );
    assert_eq!(held.vehicle().car.spin, spin);
    assert_eq!(
        held.retained_transform().unwrap().render_matrix_f64(),
        retained
    );
    assert_ne!(motion.loose()[1].vehicle().car.x, second_x);
    motion.collide(&mut game, &mut host, &edge).unwrap();
    // Hit the held body from the still-loaded side. The body itself, not an
    // invented wall, supplies the original circles/mass/support/identity.
    game = player(12.);
    game.car.x = first_pose[0] - 3.2;
    game.car.y = first_pose[1] - 0.3;
    game.tick(&edge, Controls::default(), 0.01);
    assert!(game.car.physical.is_some());
    motion.advance_loose_guarded(&edge, 0.01, false).unwrap();
    edge.0.borrow_mut().clear();
    motion.collide(&mut game, &mut host, &edge).unwrap();
    let held = &motion.loose()[0];
    assert_eq!(
        [
            held.vehicle().car.x,
            held.vehicle().car.y,
            held.vehicle().car.h
        ],
        first_pose
    );
    assert_eq!(
        [
            held.vehicle().car.vx,
            held.vehicle().car.vy,
            held.vehicle().car.w
        ],
        [0.; 3]
    );
    let hit = motion
        .events()
        .iter()
        .find(|e| e.b == Key::City(first))
        .unwrap();
    assert!(hit.kinematic_b);
    assert!(!hit.kinematic_a);
    assert!(hit.detached.is_none());
    assert!(hit.contact.hit > 0.);
    assert!(
        edge.0.borrow().is_empty(),
        "held body contact may not sample its floor"
    );
    let spin = held.vehicle().car.spin;
    let before = held.retained_transform().unwrap().render_matrix_f64();
    assert!(!motion.advance_loose_guarded(&edge, 0.01, true).unwrap());
    assert_eq!(
        motion.loose()[0]
            .retained_transform()
            .unwrap()
            .render_matrix_f64(),
        before
    );
    assert!(ids.is_live(first) && ids.is_live(second));
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    assert!(!motion.loose()[0].held());
    assert_eq!(motion.counters().resumed, 1);
    assert!(motion.loose()[0].vehicle().car.spin < spin);
    assert_eq!(ids.available(), 6);
    motion.finish_frame_without_contacts().unwrap();
    assert!(!motion.frame_pending());
    drop(motion);
    assert_eq!(ids.available(), 8);
}
#[test]
fn missing_held_body_support_refuses_before_contact_and_keeps_real_traffic_lease() {
    struct Edge;
    impl Ground for Edge {
        fn ready(&self, x: f64, _: f64) -> bool {
            x < 10.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x < 10.);
            0.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x < 10.);
            false
        }
    }
    let (_g, _batch, ids, mut host, id) = setup();
    let mut game = player(16.);
    host.vehicle_mut(id).unwrap().support.height = None;
    let before = serde_json::to_value(&game.car).unwrap();
    let body = serde_json::to_value(&host.vehicle(id).unwrap().car).unwrap();
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.advance_loose_guarded(&Edge, 0.01, false).unwrap();
    assert_eq!(
        motion.collide(&mut game, &mut host, &Edge),
        Err(Error::MissingBody)
    );
    assert_eq!(motion.fatal(), Some(Error::MissingBody));
    assert_eq!(serde_json::to_value(&game.car).unwrap(), before);
    assert_eq!(
        serde_json::to_value(&host.vehicle(id).unwrap().car).unwrap(),
        body
    );
    assert!(ids.is_live(id));
    assert!(motion.loose().is_empty());
    assert_eq!(
        motion.collide(&mut game, &mut host, &Edge),
        Err(Error::MissingBody)
    );
}
#[test]
fn actual_source_second_pass_branches_order_damage_and_same_actor_leases() {
    use serde_json::{Value, json};
    fn compare(a: &Value, b: &Value) {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => assert!(
                (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-7,
                "{a}!={b}"
            ),
            (Value::Array(a), Value::Array(b)) => {
                assert_eq!(a.len(), b.len());
                for (a, b) in a.iter().zip(b) {
                    compare(a, b);
                }
            }
            (Value::Object(a), Value::Object(b)) => {
                for (k, b) in b {
                    compare(&a[k], b);
                }
            }
            _ => assert_eq!(a, b),
        }
    }
    fn snapshot(c: &Car, loose: bool) -> Value {
        json!({"body":[c.x,c.y,c.h,c.vx,c.vy,c.w,c.spin,c.damage],"damage":c.damage_state(),"mode":if loose{"loose"}else{"traffic"}})
    }
    let fixture: Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/standing-contact.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let (g, _batch, ids, mut host, first) = setup();
        let mut actors = vec![first];
        if case["initial"].as_array().unwrap().len() == 2 {
            let sampler = SpawnSampler::new(
                &g,
                vec![g.edges()[0].clone()],
                SpawnKind::Explicit("hatch".into()),
            )
            .unwrap();
            let SpawnOutcome::Spawned(id) = host
                .traffic
                .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
                    true
                })
                .unwrap()
            else {
                panic!("source second agent")
            };
            actors.push(id);
        }
        for (i, &id) in actors.iter().enumerate() {
            let b = &case["initial"][i]["body"];
            let c = &mut host.vehicle_mut(id).unwrap().car;
            c.x = b[0].as_f64().unwrap();
            c.y = b[1].as_f64().unwrap();
            c.h = b[2].as_f64().unwrap();
            c.vx = b[3].as_f64().unwrap();
            c.vy = b[4].as_f64().unwrap();
            c.w = b[5].as_f64().unwrap();
        }
        let mut game = Game::default();
        let p = &case["parked"]["body"];
        game.car = Car::new(
            p[0].as_f64().unwrap(),
            p[1].as_f64().unwrap(),
            p[2].as_f64().unwrap(),
        );
        game.car_support.height = Some(case["definition"]["bz"].as_f64().unwrap_or(0.));
        if let Some(query) = case["queries"].as_array().unwrap().first() {
            host.standing = query["circles"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| StandingCircle {
                    body: Key::Foreground,
                    point: [
                        o["point"][0].as_f64().unwrap(),
                        o["point"][1].as_f64().unwrap(),
                    ],
                    radius: o["radius"].as_f64().unwrap(),
                })
                .collect();
        }
        let mut motion = NativeMotion::with_graph(Limits {
            slots: 8,
            loose: 8,
            ..Default::default()
        }, &sop_core::network::GraphBudget::new(Default::default()))
        .unwrap();
        motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
        motion.collide(&mut game, &mut host, &Flat).unwrap();
        motion
            .collide_standing(&mut game, &mut host, &Flat)
            .unwrap();
        assert_eq!(
            motion.counters().standing_queries,
            case["queries"].as_array().unwrap().len()
        );
        assert_eq!(
            motion.counters().standing_hits,
            case["hits"].as_array().unwrap().len()
        );
        assert_eq!(
            motion.counters().standing_resolved,
            case["resolves"].as_array().unwrap().len()
        );
        assert!(motion.counters().standing_work >= motion.counters().standing_circles);
        assert_eq!(
            motion.events().len(),
            case["resolves"].as_array().unwrap().len()
        );
        for (e, r) in motion
            .events()
            .iter()
            .zip(case["resolves"].as_array().unwrap())
        {
            assert_eq!(e.a, Key::City(actors[r["a"].as_u64().unwrap() as usize]));
            assert_eq!(e.b, Key::Foreground);
            assert!((e.contact.hit - r["hit"].as_f64().unwrap()).abs() < 1e-7);
        }
        let remaining: Vec<_> = host
            .traffic
            .agents()
            .iter()
            .map(|a| {
                actors
                    .iter()
                    .position(|&id| id == a.vehicle().id())
                    .unwrap()
            })
            .collect();
        compare(&json!(remaining), &case["remaining"]);
        let loose: Vec<_> = motion
            .loose()
            .iter()
            .map(|v| {
                actors
                    .iter()
                    .position(|&id| id == v.vehicle().id())
                    .unwrap()
            })
            .collect();
        compare(&json!(loose), &case["loose"]);
        for (i, &id) in actors.iter().enumerate() {
            let (c, loose) = if let Some(v) = host.vehicle(id) {
                (&v.car, false)
            } else {
                (
                    &motion
                        .loose()
                        .iter()
                        .find(|v| v.vehicle().id() == id)
                        .unwrap()
                        .vehicle()
                        .car,
                    true,
                )
            };
            let mut expected = case["final"][i].clone();
            expected.as_object_mut().unwrap().remove("settled");
            compare(&snapshot(c, loose), &expected);
            assert!(ids.is_live(id));
        }
        let mut expected = case["final_parked"].clone();
        expected.as_object_mut().unwrap().remove("settled");
        compare(&snapshot(&game.car, true), &expected);
        let count = motion.events().len();
        assert_eq!(
            motion.collide_standing(&mut game, &mut host, &Flat),
            Err(Error::Sequence)
        );
        assert_eq!(motion.events().len(), count);
        assert!(motion.fatal().is_none());
    }
}
#[test]
fn one_agent_with_two_queued_standing_hits_detaches_only_once() {
    let (g, _batch, ids, mut host, parked) = setup();
    let mut game = player(16.);
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    game.driving = false;
    game.car = Car::new(-100., -100., 0.);
    for _ in 0..120 {
        motion.advance_loose_guarded(&Flat, 0.05, false).unwrap();
        motion.collide(&mut game, &mut host, &Flat).unwrap();
    }
    let b = motion.loose()[0].vehicle();
    assert_eq!(b.id(), parked);
    assert!(motion.loose()[0].settled());
    let (x, y, h) = (b.car.x, b.car.y, b.car.h);
    let (fx, fy) = (h.cos(), h.sin());
    let left = [-fy, fx];
    game.car = Car::new(x + left[0] * 2.3, y + left[1] * 2.3, h);
    game.car_support.height = Some(0.);
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(actor) = host
        .traffic
        .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
            true
        })
        .unwrap()
    else {
        panic!("source fresh agent")
    };
    let a = host.vehicle_mut(actor).unwrap();
    a.car.x = x + left[0] * 1.15 - fx * 3.1;
    a.car.y = y + left[1] * 1.15 - fy * 3.1;
    a.car.h = h;
    a.car.vx = 14. * fx;
    a.car.vy = 14. * fy;
    a.car.w = 0.;
    a.support.height = Some(0.);
    host.standing.clear();
    for (key, c) in [
        (Key::City(parked), &motion.loose()[0].vehicle().car),
        (Key::Foreground, &game.car),
    ] {
        for &point in c.collision_circles().unwrap().points() {
            host.standing.push(StandingCircle {
                body: key,
                point,
                radius: c.collision_radius(),
            });
        }
    }
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    motion
        .collide_standing(&mut game, &mut host, &Flat)
        .unwrap();
    assert_eq!(motion.counters().standing_hits, 2);
    assert_eq!(motion.counters().standing_resolved, 1);
    assert!(host.traffic.agents().is_empty());
    assert_eq!(
        motion
            .events()
            .iter()
            .filter(|e| e.detached == Some(actor))
            .count(),
        1
    );
    assert_eq!(motion.loose().len(), 2);
    assert!(ids.is_live(parked) && ids.is_live(actor));
    assert_eq!(ids.available(), 6);
}
#[test]
fn standing_hit_against_held_loose_body_uses_the_real_kinematic_body() {
    let (g, _batch, ids, mut host, parked) = setup();
    let mut game = player(16.);
    let mut motion = NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    let b = &motion.loose()[0].vehicle().car;
    let pose = [b.x, b.y, b.h];
    let transform = motion.loose()[0]
        .retained_transform()
        .unwrap()
        .render_matrix_f64();
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(actor) = host
        .traffic
        .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
            true
        })
        .unwrap()
    else {
        panic!("source fresh agent")
    };
    let a = host.vehicle_mut(actor).unwrap();
    a.car.x = pose[0] - 3.1;
    a.car.y = pose[1] - 0.3;
    a.car.h = 0.;
    a.car.vx = 14.;
    a.car.vy = 0.;
    a.car.w = 0.;
    a.support.height = Some(0.);
    host.standing = b
        .collision_circles()
        .unwrap()
        .points()
        .iter()
        .map(|&point| StandingCircle {
            body: Key::City(parked),
            point,
            radius: b.collision_radius(),
        })
        .collect();
    game.driving = false;
    game.car = Car::new(-100., -100., 0.);
    struct Edge(f64);
    impl Ground for Edge {
        fn ready(&self, x: f64, _: f64) -> bool {
            x < self.0
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x < self.0);
            0.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x < self.0);
            false
        }
    }
    let edge = Edge(pose[0] + 6.);
    motion.advance_loose_guarded(&edge, 0.01, false).unwrap();
    assert!(motion.loose()[0].held());
    motion.collide(&mut game, &mut host, &edge).unwrap();
    motion
        .collide_standing(&mut game, &mut host, &edge)
        .unwrap();
    let b = motion
        .loose()
        .iter()
        .find(|v| v.vehicle().id() == parked)
        .unwrap();
    assert_eq!(
        [b.vehicle().car.x, b.vehicle().car.y, b.vehicle().car.h],
        pose
    );
    assert_eq!(
        [b.vehicle().car.vx, b.vehicle().car.vy, b.vehicle().car.w],
        [0.; 3]
    );
    assert_eq!(
        b.retained_transform().unwrap().render_matrix_f64(),
        transform
    );
    assert!(motion.events().iter().any(|e| e.a == Key::City(actor)
        && e.b == Key::City(parked)
        && e.kinematic_b
        && e.detached == Some(actor)));
    assert!(ids.is_live(actor) && ids.is_live(parked));
}
#[test]
fn standing_work_limit_refuses_before_shunt_and_cannot_replay() {
    let (_g, _batch, ids, mut host, id) = setup();
    let a = host.vehicle_mut(id).unwrap();
    a.car.x = 0.;
    a.car.y = 0.;
    a.car.vx = 14.;
    let mut game = Game::default();
    game.car = Car::new(3.3, 0.3, 0.);
    game.car_support.height = Some(0.);
    host.standing = game
        .car
        .collision_circles()
        .unwrap()
        .points()
        .iter()
        .map(|&point| StandingCircle {
            body: Key::Foreground,
            point,
            radius: game.car.collision_radius(),
        })
        .collect();
    let before = serde_json::to_value(&game.car).unwrap();
    let mut motion = NativeMotion::with_graph(Limits {
        pairs: 0,
        ..Default::default()
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    motion.advance_loose_guarded(&Flat, 0.01, false).unwrap();
    motion.collide(&mut game, &mut host, &Flat).unwrap();
    assert_eq!(
        motion.collide_standing(&mut game, &mut host, &Flat),
        Err(Error::Limit)
    );
    assert_eq!(motion.fatal(), Some(Error::Limit));
    assert!(motion.loose().is_empty());
    assert!(ids.is_live(id));
    assert_eq!(host.traffic.agents().len(), 1);
    assert_eq!(serde_json::to_value(&game.car).unwrap(), before);
    assert_eq!(
        motion.collide_standing(&mut game, &mut host, &Flat),
        Err(Error::Limit)
    );
}
#[test]
fn external_normal_receipt_keeps_hatch_authority_and_same_legacy_lease_once() {
    let (_g, _batch, ids, mut host, id) = setup();
    let mut game=player(2.);
    let state=sop_core::driving::ExternalMotion {wheel_count:4,owner:7,sequence:1,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false};
    game.car.external_motion=Some(state);
    let before=(game.car.x,game.car.y,game.car.vx,game.car.vy,game.car.w);
    let mut motion=NativeMotion::with_graph(Limits{slots:8,loose:8,..Default::default()}, &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    motion.preflight_external_contacts(1).unwrap();
    let mut records=[None;32];records[0]=Some(ExternalContact{source:Key::Foreground,response:ExternalResponse::LegacyRelay,other:Key::City(id),owner:7,sequence:1,
        contact:sop_core::driving::body_contact::Contact{hit:4.,point:[1.,0.3],normal:[1.,0.],impulse:true},impulse:[1800.,0.],incoming_velocity:[4.,0.],other_velocity:[0.;2]});
    assert_eq!(motion.queue_external_contacts_iter(7,1,[records[0],records[0]].into_iter()),Err(Error::Invalid));
    assert!(!motion.has_external_contacts(),"failed streamed validation must not publish a prefix");
    assert!(ids.is_live(id));assert!(motion.loose().is_empty());
    motion.queue_external_contacts(7,1,&records).unwrap();
    assert_eq!(motion.queue_external_contacts(7,1,&records),Err(Error::Sequence));
    // The genuine legacy actor can move later in its normal phase. Identity,
    // not equality with an obsolete pre-step pose, binds the solved effect.
    host.vehicle_mut(id).unwrap().car.x+=0.2;
    motion.advance_loose(&Flat,1./60.,false).unwrap();
    motion.collide(&mut game,&mut host,&Flat).unwrap();
    assert_eq!((game.car.x,game.car.y,game.car.vx,game.car.vy,game.car.w),before,"old resolver changed migrated body");
    assert_eq!(game.car.external_motion,Some(state));
    let v=motion.loose()[0].vehicle();assert_eq!(v.id(),id);assert!(ids.is_live(id));
    assert!((v.car.vx-1800./v.car.mass()).abs()<1e-10,"legacy owner did not receive actual opposite normal impulse");
    assert_eq!(motion.events().len(),1);assert!(motion.events()[0].crash);assert_eq!(motion.events()[0].detached,Some(id));
    assert!(!motion.has_external_contacts());
    assert_eq!(motion.queue_external_contacts(7,1,&records),Err(Error::Sequence));
}

#[test]
fn actual_full_id_retirement_is_counted_once_but_unknown_missing_owner_faults(){
 for witnessed in [true,false]{
  let(_g,_batch,ids,mut host,id)=setup();let mut game=player(2.);
  game.car.external_motion=Some(sop_core::driving::ExternalMotion {wheel_count:4,owner:7,sequence:1,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
  let mut motion=NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();let mut records=[None;32];
  records[0]=Some(ExternalContact{source:Key::Foreground,response:ExternalResponse::LegacyRelay,other:Key::City(id),owner:7,sequence:1,contact:sop_core::driving::body_contact::Contact{hit:4.,point:[1.,0.3],normal:[1.,0.],impulse:true},impulse:[1800.,0.],incoming_velocity:[4.,0.],other_velocity:[0.;2]});
  motion.queue_external_contacts(7,1,&records).unwrap();drop(host.traffic.detach(id));assert!(!ids.is_live(id));
  host.order.clear();host.retired=witnessed.then_some(id);motion.advance_loose(&Flat,1./60.,false).unwrap();
  let result=motion.collide(&mut game,&mut host,&Flat);
  assert_eq!(result.is_ok(),witnessed);assert_eq!(motion.counters().external_retired_before_effects,usize::from(witnessed));
  assert!(motion.events().is_empty());assert_eq!(motion.queue_external_contacts(7,1,&records),Err(Error::Sequence));
 }
}

#[test]
fn external_same_scene_solved_pair_delivers_gameplay_without_a_second_impulse(){
 let(_g,_batch,ids,mut host,id)=setup();let mut game=player(2.);
 let state=sop_core::driving::ExternalMotion {wheel_count:4,owner:7,sequence:1,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false};
 game.car.external_motion=Some(state);host.vehicle_mut(id).unwrap().car.external_motion=Some(state);
 let before=|c:&Car|(c.x,c.y,c.vx,c.vy,c.w);
 let a=before(&game.car);let b=before(&host.vehicle(id).unwrap().car);
 let mut motion=NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();let mut records=[None;32];
 records[0]=Some(ExternalContact{source:Key::Foreground,other:Key::City(id),response:ExternalResponse::AlreadySolved,owner:7,sequence:1,
 contact:sop_core::driving::body_contact::Contact{hit:2.,point:[1.,0.3],normal:[1.,0.],impulse:true},impulse:[1800.,0.],incoming_velocity:[4.,0.],other_velocity:[0.;2]});
 motion.queue_external_contacts(7,1,&records).unwrap();motion.advance_loose(&Flat,1./60.,false).unwrap();
 motion.collide(&mut game,&mut host,&Flat).unwrap();
 assert_eq!(before(&game.car),a);assert_eq!(before(&host.vehicle(id).unwrap().car),b);
 assert_eq!(motion.events().len(),1);assert!(ids.is_live(id));assert!(motion.loose().is_empty());
 assert_eq!(motion.queue_external_contacts(7,1,&records),Err(Error::Sequence));
}

#[test]
fn initial_owned_pair_has_no_legacy_step_query_or_replay(){
 struct Owned { game:Game,van:CityVehicle }
 impl HostBodies for Owned{
  fn game(&self)->&Game{&self.game} fn game_mut(&mut self)->&mut Game{&mut self.game}
  fn controlled_key(&self)->Key{Key::Foreground}
  fn keys(&self)->[Option<Key>;2]{[Some(Key::Foreground),Some(Key::City(self.van.id()))]}
  fn active_keys(&self)->[Option<Key>;2]{[Some(Key::Foreground),None]}
  fn body(&self,key:Key)->Option<Body<'_>>{let(car,support)=if key==Key::Foreground{(&self.game.car,&self.game.car_support)}else if key==Key::City(self.van.id()){(&self.van.car,&self.van.support)}else{return None;};Some(Body{car,support,held:false,transform:None})}
  fn car_mut(&mut self,key:Key)->Option<&mut Car>{if key==Key::Foreground{Some(&mut self.game.car)}else if key==Key::City(self.van.id()){Some(&mut self.van.car)}else{None}}
  fn pair_mut(&mut self,a:Key,b:Key)->Option<(&mut Car,&mut Car)>{match(a,b){(Key::Foreground,Key::City(id))if id==self.van.id()=>Some((&mut self.game.car,&mut self.van.car)),(Key::City(id),Key::Foreground)if id==self.van.id()=>Some((&mut self.van.car,&mut self.game.car)),_=>None}}
  fn refresh_transform(&mut self,_:Key,_:&impl Ground)->Result<(),Error>{Ok(())}
  fn record_impact(&mut self,a:Key,b:Key,hit:f64){HostBodies::record_impact(&mut self.game,a,b,hit);}
 }
 for legacy in [true,false]{
  let budget=sop_core::network::GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();
  let car=Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),2.,0.,0.).unwrap();
  let van=CityVehicle::from_restored_four_wheel(&budget,&ids,car,Default::default(),"#12AbEF").unwrap();
  let mut host=Owned{game:player(2.),van};let id=host.van.id();
  let state=sop_core::driving::ExternalMotion {wheel_count:4,owner:7,sequence:1,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false};
  host.game.car.external_motion=Some(state);host.van.car.external_motion=Some(state);
  let before=(host.game.car.x,host.game.car.vx,host.van.car.x,host.van.car.vx,host.game.elapsed);
  let mut motion=NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();assert!(motion.initial_external_ready());motion.preflight_external_contacts(1).unwrap();
  let mut records=[None;32];records[0]=Some(ExternalContact{source:Key::Foreground,other:Key::City(id),response:if legacy{ExternalResponse::LegacyRelay}else{ExternalResponse::AlreadySolved},owner:7,sequence:1,
   contact:sop_core::driving::body_contact::Contact{hit:2.,point:[1.,0.3],normal:[1.,0.],impulse:true},impulse:[1800.,0.],incoming_velocity:[4.,0.],other_velocity:[0.;2]});
  motion.queue_external_contacts(7,1,&records).unwrap();let result=motion.finish_initial_external_owned(&mut host,&Flat);
  assert_eq!((host.game.car.x,host.game.car.vx,host.van.car.x,host.van.car.vx,host.game.elapsed),before);
  assert!(ids.is_live(id));assert_eq!(motion.counters().moved,0);
  if legacy{assert_eq!(result,Err(Error::Provider));assert!(motion.has_external_contacts());assert!(motion.events().is_empty());}
  else{result.unwrap();assert_eq!(motion.events().len(),1);assert!(!motion.has_external_contacts());assert!(motion.initial_external_ready());assert_eq!(motion.finish_initial_external_owned(&mut host,&Flat),Err(Error::Sequence));}
 }
}

#[test]
fn actual_rail_contact_preserves_city_lease_no_smash_and_rejects_replayed_frame(){
    use native_motion::trams::{TramKey,TramBody,Frame};
    use sop_core::trams::{TramId,Part};
    let (graph,_batch,ids,mut traffic,id)=setup();
    {let c=&mut traffic.vehicle_mut(id).unwrap().car;c.x=0.;c.y=2.;}
    let mut game=player(0.);game.car.x=100.;
    let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();motion.prepare_trams(graph.budget()).unwrap();
    let scope=std::sync::Arc::new(());let parts=[-10.45,0.,10.45].map(|x|Part{x,y:0.,angle:0.});
    let circles=std::array::from_fn(|i|[parts[i/7].x+[-3.85,-2.57,-1.28,0.,1.28,2.57,3.85][i%7],0.]);
    let bodies=[TramBody{key:TramKey::new(scope.clone(),7,TramId(1)),point:[0.,0.],velocity:[0.,5.],height:Some(0.),circles,parts,heights:[Some(0.);3],shove:[None;64],shove_count:0}];
    assert_eq!(motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,7,1,&bodies,None)),Err(Error::Sequence));
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    motion.collide_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
    motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
    let paint=traffic.vehicle(id).unwrap().paint().to_owned();let before=ids.available();
    motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,7,1,&bodies,None)).unwrap();
    assert!(traffic.vehicle(id).is_none());let body=motion.vehicle(id).unwrap();assert_eq!(body.id(),id);assert_eq!(body.paint(),paint);assert_eq!(body.car.damage,0.);assert!(body.car.damage_state().unwrap().blows().is_empty());assert!(body.car.vy>0.);assert_eq!(ids.available(),before);assert!(ids.is_live(id));
    assert!(motion.events().is_empty());assert_eq!(motion.tram_events().len(),1);let hit=&motion.tram_events()[0];assert_eq!(hit.detached,Some(id));assert_eq!(hit.car,Key::City(id));assert_eq!(hit.tram.id(),TramId(1));assert_eq!(hit.mass,30000.);assert!(!hit.controlled);
    let after=serde_json::to_value(&body.car).unwrap();
    assert_eq!(motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,7,1,&bodies,None)),Err(Error::Sequence));assert_eq!(serde_json::to_value(&motion.vehicle(id).unwrap().car).unwrap(),after);assert_eq!(motion.tram_events().len(),1);
}
#[test]
fn rigid_tram_receipt_keeps_solved_car_pose_and_velocity_and_rejects_new_view_of_same_batch(){
    use native_motion::trams::{TramKey,TramBody,Frame,RigidContacts};
    use sop_core::trams::{TramId,Part};
    struct Solved;
    impl RigidContacts for Solved{
        fn stamp(&self)->Result<(u64,u64),Error>{Ok((7,1))}
        fn covers(&self,epoch:u32,body:&TramBody)->bool{epoch==7&&body.key.id()==TramId((1<<63)+17)}
        fn contact(&self,_:u32,_:TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{(car==Key::Foreground).then_some(sop_core::driving::body_contact::Contact{hit:5.,point:[0.,0.],normal:[1.,0.],impulse:true})}
    }
    let(graph,_batch,_ids,mut traffic,id)=setup();traffic.vehicle_mut(id).unwrap().car.x=100.;
    let mut game=player(2.);game.car.external_motion=Some(sop_core::driving::ExternalMotion{wheel_count:4,owner:7,sequence:1,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
    let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();motion.prepare_trams(graph.budget()).unwrap();motion.preflight_external_contacts(0).unwrap();motion.queue_car_contacts_iter(7,1,std::iter::empty()).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();motion.collide_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
    let scope=std::sync::Arc::new(());let parts=[-10.45,0.,10.45].map(|x|Part{x,y:0.,angle:0.});
    let circles=std::array::from_fn(|i|[parts[i/7].x+[-3.85,-2.57,-1.28,0.,1.28,2.57,3.85][i%7],0.]);
    let bodies=[TramBody{key:TramKey::new(scope.clone(),7,TramId((1<<63)+17)),point:[0.,0.],velocity:[0.,5.],height:Some(0.),circles,parts,heights:[Some(0.);3],shove:[None;64],shove_count:0}];
    let before=serde_json::to_value(&game.car).unwrap();
    motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,7,9,&bodies,None).with_rigid(&Solved)).unwrap();
    assert_eq!(serde_json::to_value(&game.car).unwrap(),before,"later Source effects cannot resolve the car again");assert_eq!(game.last_impact,5.);assert_eq!(motion.tram_events().len(),1);assert_eq!(motion.tram_events()[0].tram.id(),TramId((1<<63)+17));
    assert_eq!(motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,7,10,&bodies,None).with_rigid(&Solved)),Err(Error::Sequence));assert_eq!(motion.tram_events().len(),1);assert_eq!(serde_json::to_value(&game.car).unwrap(),before);
}
#[test]
fn only_actual_driven_tram_releases_report_at_the_transferred_body() {
    use native_motion::trams::{TramKey,TramBody,Frame,RigidContacts};
    use sop_core::trams::{TramId,Part};
    struct Rider(bool);
    impl CycleEffects for Rider {
        fn preflight(&mut self, _:Key, car:&Car)->Result<(),Error>{
            assert!(car.four_wheel().is_some());Ok(())
        }
        fn throw_rider(&mut self,_:Key,_:&mut Car,_:[f64;2],_:u8)->Result<(),Error>{
            assert!(!self.0);
            self.0=true;Ok(())
        }
    }
    struct Receipt(f64);
    impl RigidContacts for Receipt {
        fn stamp(&self)->Result<(u64,u64),Error>{Ok((7,1))}
        fn covers(&self,epoch:u32,body:&TramBody)->bool{epoch==7&&body.key.id()==TramId(401)}
        fn contact(&self,_:u32,_:TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{
            (self.0>=0. && matches!(car,Key::City(_))).then_some(sop_core::driving::body_contact::Contact{
                hit:self.0,point:[3.,0.],normal:[1.,0.],impulse:true
            })
        }
        fn shove_overlap(&self,_:u32,_:TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{
            (self.0 == -1. && matches!(car,Key::City(_))).then_some(sop_core::driving::body_contact::Contact{
                hit:0.,point:[3.,0.],normal:[1.,0.],impulse:false
            })
        }
    }
    for (riding,driving,hit,shove) in [
        (false,false,5.,false),(true,false,5.,false),(true,true,0.9,false),
        (true,true,1.,false),(true,true,0.,true),(true,true,9.,true),
        (true,true,-1.,true),(true,true,-1.,false),(true,true,-2.,true)
    ] {
        let (graph,_batch,_ids,mut traffic,id)=setup();
        let car=&mut traffic.vehicle_mut(id).unwrap().car;
        car.external_motion=Some(sop_core::driving::ExternalMotion{wheel_count:4,owner:7,sequence:1,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
        let before=[car.x,car.y];
        let mut game=player(0.);
        game.car.x=100.;
        let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        motion.prepare_trams(graph.budget()).unwrap();
        motion.preflight_external_contacts(0).unwrap();
        motion.queue_car_contacts_iter(7,1,std::iter::empty()).unwrap();
        motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
        motion.collide_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
        motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
        let scope=std::sync::Arc::new(());
        let parts=[-10.45,0.,10.45].map(|x|Part{x,y:0.,angle:0.});
        let circles=std::array::from_fn(|i|[parts[i/7].x+[-3.85,-2.57,-1.28,0.,1.28,2.57,3.85][i%7],0.]);
        let mut keys=[None;64];
        if shove {keys[0]=Some(sop_core::traffic::CarKey(id.encoded()));}
        let tid=TramId(401);
        let bodies=[TramBody{key:TramKey::new(scope.clone(),7,tid),point:[0.,0.],velocity:[0.,5.],height:Some(0.),circles,parts,heights:[Some(0.);3],shove:keys,shove_count:usize::from(shove)}];
        let receipt=Receipt(hit);
        let frame=Frame::new(&scope,7,9,&bodies,riding.then_some(tid)).with_driver(driving).with_rigid(&receipt);
        let mut count=0;
        let mut effect=Rider(false);
        motion.collide_trams_with_releases(&mut game,&mut traffic,&Flat,&mut effect,frame,
            &mut |m,_,traffic,effects,at|{
                assert!(effects.0);
                assert!(traffic.vehicle(id).is_none());
                assert!(m.vehicle(id).is_some());
                assert_eq!(at,before);
                count+=1;Ok(())
            }).unwrap();
        assert_eq!(effect.0,hit>=1.||(shove&&hit>=-1.));
        assert_eq!(count,usize::from(effect.0&&driving&&riding));
        assert_eq!(motion.tram_events().len(),usize::from(effect.0));
        if let Some(event)=motion.tram_events().first(){
            assert_eq!(event.rigid_shove,shove);
            assert_eq!(event.contact.hit,hit.max(0.));
            if hit<0. {assert!(!event.contact.impulse);}
        }
    }
}

#[test]
fn actual_three_part_tram_broadphase_is_not_contact_but_true_contacts_still_require_coverage(){
    use native_motion::trams::{TramKey,TramBody,Frame,RigidContacts};use sop_core::trams::{TramId,Part};
    let mut largest=0f64;
    for profile in sop_core::vehicle::profiles().chain([sop_core::vehicle::FourWheelClass::Bus,sop_core::vehicle::FourWheelClass::Minibus,sop_core::vehicle::FourWheelClass::Ambulance].into_iter().map(|class|sop_core::vehicle::profile(class,None).unwrap())){
        let car=Car::from_profile(profile,0.,0.,0.).unwrap();
        // max Source circle offset+car radius equals half the authored car
        // length; actual tram offsets3.85 + radius1.25 complete this bound.
        largest=largest.max(car.dimensions().length/2.+3.85+1.25);
    }
    assert!(largest<16.,"current catalogue and actual bus/medical circle contacts fit the part-centre envelope");
    eprintln!("current catalogue+bus/medical maximum Source circle contact reach from tram part centre={largest}m");
    struct Unselected{coverage:std::cell::Cell<usize>,solved:bool}
    impl RigidContacts for Unselected{
        fn stamp(&self)->Result<(u64,u64),Error>{Ok((2,4539))}
        fn covers(&self,_:u32,_:&TramBody)->bool{self.coverage.set(self.coverage.get()+1);false}
        fn contact(&self,_:u32,_:TramId,_:Key)->Option<sop_core::driving::body_contact::Contact>{self.solved.then_some(sop_core::driving::body_contact::Contact{hit:1.,point:[0.;2],normal:[1.,0.],impulse:true})}
    }
    // Real R27 source/frozen344 roster. The analytic car probes the ordinary
    // broadphase corridor20m east, then its genuine colliding centre. This is
    // a CPU receiver/qualification proof, not another live-world replay.
    let parts=[Part{x:-4360.607126648795,y:2290.137194103624,angle:1.6852689240971899},Part{x:-4361.800754421514,y:2300.5188005660234,angle:1.6852689240971972},Part{x:-4362.9943821942325,y:2310.9004070284227,angle:1.685268924097319}];
    for (touching,solved) in [(false,false),(true,false),(false,true)]{
        let(graph,_batch,_ids,mut traffic,id)=setup();traffic.vehicle_mut(id).unwrap().car.x=100.;
        let mut game=player(0.);game.car.x=parts[1].x+if touching{0.}else{20.};game.car.y=parts[1].y;
        game.car.external_motion=Some(sop_core::driving::ExternalMotion{wheel_count:4,owner:2,sequence:4539,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
        let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();motion.prepare_trams(graph.budget()).unwrap();motion.preflight_external_contacts(0).unwrap();motion.queue_car_contacts_iter(2,4539,std::iter::empty()).unwrap();
        motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();motion.collide_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();
        let scope=std::sync::Arc::new(());let circles=std::array::from_fn(|i|{let p=parts[i/7];let d=[-3.85,-2.57,-1.28,0.,1.28,2.57,3.85][i%7];[p.x+p.angle.cos()*d,p.y+p.angle.sin()*d]});
        let bodies=[TramBody{key:TramKey::new(scope.clone(),2,TramId(344)),point:[parts[1].x,parts[1].y],velocity:[0.;2],height:Some(0.),circles,parts,heights:[Some(0.);3],shove:[None;64],shove_count:0}];
        let rigid=Unselected{coverage:std::cell::Cell::new(0),solved};let before=serde_json::to_value(&game.car).unwrap();
        let result=motion.collide_trams_without_cycles(&mut game,&mut traffic,&Flat,Frame::new(&scope,2,4540,&bodies,None).with_rigid(&rigid));
        if touching||solved{assert_eq!(result,Err(Error::Sequence));assert_eq!(rigid.coverage.get(),1);}else{result.unwrap();assert_eq!(rigid.coverage.get(),0);assert!(motion.tram_events().is_empty());}
        assert_eq!(serde_json::to_value(&game.car).unwrap(),before);assert!(motion.loose().is_empty());assert!(traffic.vehicle(id).is_some());
    }
}


/// Actual Source parked owner is a read-only broad-query participant until the
/// existing activation moves its same lease into Motion. No DTO becomes a Car.
struct ParkedQueries {
    traffic: TrafficHost,
    parked: Option<sop_core::traffic::ParkedCar>,
    key: CityActorId,
}
impl TrafficAccess for ParkedQueries {
    fn candidates(&self, _: [f64;2], _: f64, out:&mut Candidates)->Result<(),Error>{
        out.push(Key::City(self.key))
    }
    fn resting_body(&self,id:CityActorId)->Result<Option<Body<'_>>,Error>{
        Ok(self.parked.as_ref().filter(|p|p.id()==id).map(|p|Body{
            car:p.car(),support:p.support(),held:false,
            transform:Some(sop_core::presentation::car_transform(p.car(),p.support(),&Flat).unwrap()),
        }))
    }
    fn vehicle(&self,id:CityActorId)->Option<&CityVehicle>{self.traffic.vehicle(id)}
    fn vehicle_mut(&mut self,id:CityActorId)->Option<&mut CityVehicle>{self.traffic.vehicle_mut(id)}
    fn take_for_shunt(&mut self,id:CityActorId)->Option<CityVehicle>{self.traffic.take_for_shunt(id)}
}
impl StandingTrafficAccess for ParkedQueries {
    fn traffic_actors(&self,out:&mut Candidates)->Result<(),Error>{self.traffic.traffic_actors(out)}
    fn resting_circles(&self,_:[f64;2],_:f64,out:&mut StandingCircles)->Result<(),Error>{
        if let Some(p)=&self.parked {
            let circles=p.car().collision_circles().map_err(Error::Contact)?;
            for point in circles.points(){out.push(StandingCircle{body:Key::City(p.id()),point:*point,radius:circles.radius})?;}
        }
        Ok(())
    }
}
fn dormant_query(point:[f64;2])->(DriveGraph,sop_core::network::DriveBatch,CityIds,ParkedQueries){
    let (graph,batch,_ids,mut traffic,actor)=setup();
    {let car=&mut traffic.vehicle_mut(actor).unwrap().car;car.x=0.;car.y=0.;car.vx=5.;}
    let ids=CityIds::new_with_parked_pool(graph.budget(),1,1,1).unwrap();
    let pool=ids.parked_pool().unwrap();let mut count=pool.reserve_capacity(1).unwrap();
    let (profile,paint)=sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch,&mut||0.5).unwrap();
    let car=Car::from_profile(profile,point[0],point[1],0.).unwrap();
    let mut support=sop_core::support::Support::default();support.height=Some(0.);support.level=Some(0);
    let parked=sop_core::traffic::ParkedCar::from_prepared(&pool,&mut count,car,support,paint).unwrap();let key=parked.id();
    (graph,batch,ids,ParkedQueries{traffic,parked:Some(parked),key})
}
#[test]
fn dormant_parked_broad_queries_read_real_owner_without_demanding_mutable_traffic(){
    let (graph,_batch,ids,mut query)=dormant_query([0.,6.]);
    let key=query.key;
    let original=serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap();
    let mut game=player(0.);
    let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    let mut callbacks=0;
    motion.collide_owned_without_cycles_with_contacts(&mut game,&mut query,&Flat,&mut|_,_,_,_|{callbacks+=1;Ok(())}).unwrap();
    motion.collide_standing_owned_without_cycles(&mut game,&mut query,&Flat).unwrap();
    assert_eq!(callbacks,0);assert!(motion.events().is_empty());
    assert_eq!(motion.counters().standing_hits,0);
    assert_eq!(serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap(),original);
    assert!(ids.is_live(key));assert!(query.vehicle(key).is_none());assert!(motion.vehicle(key).is_none());
}
#[test]
fn dormant_parked_touch_refuses_before_effects_and_activation_moves_the_same_lease(){
    let (graph,_batch,ids,mut query)=dormant_query([1.,0.]);
    let key=query.key;
    let original=serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap();
    let mut game=player(0.);
    let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    let mut callbacks=0;
    assert_eq!(motion.collide_owned_without_cycles_with_contacts(&mut game,&mut query,&Flat,&mut|_,_,_,_|{callbacks+=1;Ok(())}),Err(Error::DormantContact));
    assert_eq!(callbacks,0);assert!(motion.events().is_empty());
    assert_eq!(serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap(),original);
    assert!(ids.is_live(key));assert!(motion.vehicle(key).is_none());
    // Activation is the existing linear transfer, not a mutable query fallback.
    let parked=query.parked.take().unwrap();let proof=parked.prepare_activation(graph.budget()).unwrap();
    let vehicle=match parked.activate(proof){Ok(v)=>v,Err(_)=>panic!("same parked owner activation")};
    let mut activated=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();
    activated.insert_source_parked(1,vehicle,&ids.parked_pool().unwrap(),&Flat).map_err(|e|e.error).unwrap();
    assert_eq!(activated.vehicle(key).unwrap().id(),key);assert!(ids.is_live(key));
    assert_eq!(serde_json::to_value(&activated.vehicle(key).unwrap().car).unwrap(),original);
    assert!(query.resting_body(key).unwrap().is_none());
}

#[test]
fn dormant_parked_standing_touch_refuses_before_source_shunt_or_damage(){
    let (graph,_batch,ids,mut query)=dormant_query([1.,0.]);
    let key=query.key;
    let original=serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap();
    let mut game=player(0.);game.car.x=100.;
    let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    motion.collide_owned_without_cycles(&mut game,&mut query,&Flat).unwrap();
    assert_eq!(motion.collide_standing_owned_without_cycles(&mut game,&mut query,&Flat),Err(Error::DormantContact));
    assert!(motion.events().is_empty());assert!(motion.loose().is_empty());assert!(ids.is_live(key));
    assert_eq!(serde_json::to_value(query.parked.as_ref().unwrap().car()).unwrap(),original);
}
