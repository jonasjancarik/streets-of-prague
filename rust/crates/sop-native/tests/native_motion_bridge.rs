#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_motion::NativeMotion;
use native_motion_bridge::NativeMotionBridge;
use native_traffic::{BodyKey, Candidates, Density, Frame, NativeTraffic, Profile};
use sop_core::{
    city_identity::CityIds,
    driving::{Car, Controls},
    network::DriveGraph,
    play::{Game, Ground},
    traffic::traffic_wanted,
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
fn input<'a>(
    game: &'a Game,
    edges: &'a [std::sync::Arc<sop_core::network::DriveEdge>],
    offscreen: &'a mut dyn FnMut(f64, f64) -> bool,
    quiet: bool,
) -> Frame<'a> {
    Frame {
        game,
        dt: 1. / 60.,
        clock: 0.,
        density: Density {
            graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
            country: 1.,
            quiet,
        },
        edges: Candidates::Ready(edges),
        offscreen,
        profile: Profile::NativeKnownActors,
    }
}
#[test]
fn actual_native_controller_hash_hands_same_car_to_loose_then_retains_one_render_pose() {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
        .unwrap();
    let mut g = DriveGraph::default();
    let _batch = g
        .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
        .unwrap();
    let edges = vec![g.edges()[0].clone()];
    let ids = CityIds::new(g.budget(), 1024).unwrap();
    let mut traffic = NativeTraffic::new(&g, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::new(Default::default()).unwrap();
    let mut bridge = NativeMotionBridge::new().unwrap();
    let mut draws = 0;
    let mut random = || {
        let r = case["random"][draws].as_f64().unwrap_or(0.5);
        draws += 1;
        r
    };
    let mut offscreen = |_, _| false;
    let mut game = Game::default();
    traffic
        .initialize(
            &g,
            &Flat,
            &mut input(&game, &edges, &mut offscreen, false),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert_eq!(traffic.poses().len(), 1);
    assert!(bridge.loose_poses().is_empty());
    let original = traffic.poses()[0];
    let id = original.id;
    let paint = original.paint;
    game.driving = true;
    game.car = Car::new(original.x - 3.2, original.y - 0.3, 0.);
    game.car.vx = 16.;
    game.tick(&Flat, Controls::default(), 1. / 60.);
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    let receipt = bridge
        .step_traffic(
            &g,
            &Flat,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, false),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    assert!(receipt.updated);
    let live = traffic.vehicle(id).unwrap();
    assert_eq!(live.id(), id);
    let live_x = live.car.x;
    let origin = traffic.honk_origins().iter().find(|o| o.id == id).unwrap();
    assert_eq!(origin.x, original.x);
    assert_ne!(origin.x, live_x);
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Flat)
        .unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert!(traffic.agents().is_empty());
    assert!(traffic.poses().is_empty());
    assert_eq!(motion.loose().len(), 1);
    assert!(ids.is_live(id));
    let pose = bridge.loose_poses()[0];
    assert_eq!(pose.id, id);
    assert_eq!(pose.paint, paint);
    assert_eq!(bridge.merged_poses(&traffic).count(), 1);
    assert!(motion.events().iter().any(|e| e.detached == Some(id)));
    assert_eq!(ids.available(), 1023);
    let status = bridge.status(&motion);
    assert!(status["fault"].is_null());
    assert_eq!(status["poses"][0]["id"], serde_json::to_value(id).unwrap());
    assert!(status["events"][0]["hit"].as_f64().unwrap() > 0.);
    let old_x = pose.x;
    game.tick(&Flat, Controls::default(), 1. / 60.);
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    bridge
        .step_traffic(
            &g,
            &Flat,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, true),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    let mut keys = Vec::new();
    traffic
        .frozen_cars_near([pose.x, pose.y], 8., &mut |key| {
            keys.push(key);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        keys.iter().filter(|&&key| key == BodyKey::City(id)).count(),
        1
    );
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Flat)
        .unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert_ne!(bridge.loose_poses()[0].x, old_x);
    // Pause/CPU extraction for GPU recreation never replaces these owners.
    game.paused = true;
    let before = serde_json::to_value(bridge.loose_poses()).unwrap();
    assert!(!motion.advance_loose_guarded(&Flat, 1. / 60., true).unwrap());
    let receipt = bridge
        .step_traffic(
            &g,
            &Flat,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, true),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    assert!(!receipt.updated);
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Flat)
        .unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert_eq!(serde_json::to_value(bridge.loose_poses()).unwrap(), before);
    assert!(ids.is_live(id));
    game.paused = false;
    struct Missing;
    impl Ground for Missing {
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("held controller may not sample ground")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("held controller may not query collision")
        }
    }
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    let receipt = bridge
        .step_traffic(
            &g,
            &Missing,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, true),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    assert!(!receipt.updated);
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Missing)
        .unwrap();
    assert!(!motion.frame_pending());
    assert!(motion.events().is_empty());
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    bridge
        .step_traffic(
            &g,
            &Flat,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, true),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Flat)
        .unwrap();
    drop(motion);
    assert_eq!(ids.available(), 1024);
}
#[test]
fn real_native_ai_impacts_foreground_parked_car_through_the_second_pass() {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let c = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
        .unwrap();
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    let edges = [graph.edges()[0].clone()];
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::new(Default::default()).unwrap();
    let mut bridge = NativeMotionBridge::new().unwrap();
    let mut n = 0;
    let mut random = || {
        let r = c["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        r
    };
    let mut offscreen = |_, _| false;
    let mut game = Game::default();
    traffic
        .initialize(
            &graph,
            &Flat,
            &mut input(&game, &edges, &mut offscreen, false),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    let p = traffic.poses()[0];
    game.car = Car::new(p.x + 3.2, p.y + 0.3, 0.);
    game.driving = false;
    let before = game.car.x;
    game.tick(&Flat, Controls::default(), 1. / 60.);
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    bridge
        .step_traffic(
            &graph,
            &Flat,
            &mut traffic,
            &motion,
            &mut input(&game, &edges, &mut offscreen, false),
            &mut random,
            &mut |_| true,
        )
        .unwrap();
    bridge
        .collide(&mut motion, &mut traffic, &mut game, &Flat)
        .unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert!(game.car.x > before);
    assert!(game.car.vx > 0.);
    assert!(!game.car.damage_state().unwrap().undamaged());
    assert_eq!(motion.counters().standing_resolved, 1);
    assert_eq!(motion.loose().len(), 1);
    assert_eq!(motion.loose()[0].vehicle().id(), p.id);
    assert!(traffic.poses().is_empty());
    assert_eq!(bridge.loose_poses()[0].id, p.id);
    assert!(
        motion
            .events()
            .iter()
            .any(|e| e.a == native_motion::Key::City(p.id)
                && e.b == native_motion::Key::Foreground
                && e.detached == Some(p.id))
    );
    assert!(ids.is_live(p.id));
    assert_eq!(ids.available(), 1023);
    assert!(bridge.fault().is_none());
}
