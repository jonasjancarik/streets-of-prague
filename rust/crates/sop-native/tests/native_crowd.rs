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
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
use native_crowd::NativeCrowd;
use native_motion::NativeMotion;
use native_motion_bridge::NativeMotionBridge;
use native_traffic::{Candidates, Density, Frame, NativeTraffic, Profile};
use sop_core::{
    city_identity::CityIds,
    crowd::Wardrobe,
    network::{DriveGraph, WalkGraph},
    play::{Game, Ground},
    traffic::traffic_wanted,
};
use std::cell::Cell;
struct Grid {
    missing: Cell<bool>,
}
impl Ground for Grid {
    fn height(&self, x: f64, _: f64) -> f64 {
        assert!(self.ready(x, 0.), "unknown terrain must not be sampled");
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn ready(&self, x: f64, _: f64) -> bool {
        !self.missing.get() || x < 50.
    }
}
fn input<'a>(
    game: &'a Game,
    edges: &'a [std::sync::Arc<sop_core::network::DriveEdge>],
    offscreen: &'a mut dyn FnMut(f64, f64) -> bool,
) -> Frame<'a> {
    Frame {
        game,
        dt: 1. / 60.,
        clock: 0.,
        density: Density {
            graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
            country: 1.,
            quiet: false,
        },
        edges: Candidates::Ready(edges),
        offscreen,
        profile: Profile::NativeKnownActors,
    }
}
#[test]
fn actual_native_people_snapshot_reaches_traffic_and_individual_hold_preserves_ids() {
    let world = Grid {
        missing: Cell::new(false),
    };
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
        .unwrap();
    let mut drive = DriveGraph::default();
    let _batch = drive
        .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
        .unwrap();
    let edges = vec![drive.edges()[0].clone()];
    let ids = CityIds::new(drive.budget(), 1024).unwrap();
    let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
    let mut game = Game::default();
    let mut offscreen = |_, _| false;
    let mut draws = 0;
    let mut traffic_rng = || {
        let v = case["random"][draws].as_f64().unwrap_or(0.5);
        draws += 1;
        v
    };
    traffic
        .initialize(
            &drive,
            &world,
            &mut input(&game, &edges, &mut offscreen),
            &mut traffic_rng,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(traffic.agents().len(), 1);
    let mut walk = WalkGraph::with_budget(drive.budget().clone());
    let _wb=walk.add_batch(serde_json::from_value(serde_json::json!([{"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}])).unwrap()).unwrap();
    let mut crowd = NativeCrowd::new(&walk, ids.clone(), 2).unwrap();
    crowd.sync_graph(&walk, 1).unwrap();
    crowd
        .prepare_first(&walk, &world, [76., -2.], Wardrobe::default(), &mut || 0.7)
        .unwrap();
    assert_eq!(crowd.pending().unwrap().appearance.choice, 9);
    let pending = crowd.pending().unwrap().appearance;
    assert_eq!(crowd.admit(&world, &mut |_| false).unwrap(), None);
    assert_eq!(crowd.pending().unwrap().appearance, pending);
    assert_eq!(ids.available(), 1023);
    let held_id = crowd.admit(&world, &mut |_| true).unwrap().unwrap();
    crowd
        .prepare_first(&walk, &world, [15., -2.], Wardrobe::default(), &mut || 0.7)
        .unwrap();
    let neighbor_id = crowd.admit(&world, &mut |_| true).unwrap().unwrap();
    assert_ne!(held_id, neighbor_id);
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &world).unwrap();
    let initial = crowd.poses()[0];
    let mut run = |crowd: &mut NativeCrowd, game: &mut Game| {
        crowd.prepare_frame(&world).unwrap();
        motion
            .advance_loose_guarded(&world, 1. / 60., false)
            .unwrap();
        let receipt = bridge
            .step_traffic_with_people(
                &drive,
                &world,
                &mut traffic,
                &motion,
                &mut input(game, &edges, &mut offscreen),
                crowd.pre_traffic(),
                &mut traffic_rng,
                &mut |_| true,
            )
            .unwrap();
        assert!(receipt.updated);
        let c = crowd
            .update(
                &walk,
                &world,
                game,
                &traffic,
                &motion,
                1. / 60.,
                receipt.updated,
                1.,
                false,
                &mut || 0.7,
                &mut |_, _| true,
            )
            .unwrap();
        if crowd.step_sequence() == 1 {
            assert!(
                traffic.agents()[0].vehicle().car.braking,
                "traffic sees the actual pre-Crowd person in its lane"
            );
        }
        assert!(
            crowd
                .update(
                    &walk,
                    &world,
                    game,
                    &traffic,
                    &motion,
                    1. / 60.,
                    receipt.updated,
                    1.,
                    false,
                    &mut || panic!("replay consumes no RNG"),
                    &mut |_, _| true
                )
                .is_err()
        );
        bridge
            .collide(&mut motion, &mut traffic, game, &world)
            .unwrap();
        bridge.refresh_poses(&motion, &mut traffic, &world).unwrap();
        c
    };
    run(&mut crowd, &mut game);
    assert!(crowd.poses()[0].x > initial.x);
    let retained = crowd.poses()[0];
    let neighbor_x = crowd.poses()[1].x;
    world.missing.set(true);
    for _ in 0..12 {
        assert_eq!(run(&mut crowd, &mut game).held, 1)
    }
    assert_eq!(crowd.poses()[0].x, retained.x);
    assert_eq!(crowd.poses()[0].animation.t, retained.animation.t);
    assert!(crowd.poses()[0].held);
    assert!(crowd.poses()[1].x > neighbor_x);
    world.missing.set(false);
    assert_eq!(run(&mut crowd, &mut game).held, 0);
    assert!(crowd.poses()[0].x > retained.x);
    assert_eq!(crowd.poses()[0].id, held_id);
    assert!(ids.is_live(held_id));
    let before = crowd.poses()[0];
    game.paused = true;
    assert!(
        !crowd
            .update(
                &walk,
                &world,
                &game,
                &traffic,
                &motion,
                1. / 60.,
                false,
                1.,
                false,
                &mut || panic!("pause RNG"),
                &mut |_, _| true
            )
            .unwrap()
            .updated
    );
    assert_eq!(crowd.poses()[0].x, before.x);
    assert_eq!(crowd.poses()[0].id, before.id);
    // Renderer/device replacement has no operation on these owned CPU objects.
    assert!(ids.is_live(neighbor_id));
    assert_eq!(crowd.poses().len(), 2);
    assert_eq!(crowd.pre_traffic().len(), 2);
}

#[test]
fn confiscated_original_is_absent_from_owned_crowd_snapshot_after_cell_arrival() {
    use native_motion::{HostBodies, Key};
    use native_player_vehicle::{NativePlayerVehicle, Retired};
    let world = Grid {
        missing: Cell::new(false),
    };
    let mut drive = DriveGraph::default();
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let _roads = drive
        .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
        .unwrap();
    let mut walk = WalkGraph::with_budget(drive.budget().clone());
    let _paths=walk.add_batch(serde_json::from_value(serde_json::json!([{"id":"cell-walk","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}])).unwrap()).unwrap();
    let ids = CityIds::new(drive.budget(), 1024).unwrap();
    let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut game = Game::default();
    let mut owner = NativePlayerVehicle::default();
    owner.prepare_original(&mut game, &world).unwrap();
    game.driving = true;
    game.car.vx = 12.; // Genuine retired storage must never become a civilian threat.
    let mut kept = owner.keep_if_driving(4, &game).unwrap();
    game.driving = false;
    let retired = owner.retire_kept(4, &game, &mut motion, &mut kept).unwrap();
    let Retired::Original(proof) = retired else {
        panic!("actual taken Original proof")
    };
    assert!(proof.owns(&owner));
    assert!(owner.body(&game, Key::Foreground).is_none());
    let car = serde_json::to_value(&game.car).unwrap();
    let support = serde_json::to_value(&game.car_support).unwrap();
    let mut crowd = NativeCrowd::new(&walk, ids.clone(), 1).unwrap();
    crowd.sync_graph(&walk, 1).unwrap();
    crowd
        .prepare_first(&walk, &world, [15., -2.], Wardrobe::default(), &mut || 0.7)
        .unwrap();
    let person = crowd.admit(&world, &mut |_| true).unwrap().unwrap();
    let look = crowd.poses()[0].appearance;
    game.walker.x = 15.;
    game.walker.y = -2.;
    let edges = Vec::new();
    let mut invisible = |_, _| false;
    let mut init = input(&game, &edges, &mut invisible);
    init.density.graphics = 0.;
    traffic
        .initialize(
            &drive,
            &world,
            &mut init,
            &mut || panic!("zero density has no constructor"),
            &mut |_| true,
        )
        .unwrap();
    for _ in 0..3 {
        crowd.prepare_frame(&world).unwrap();
        motion
            .advance_loose_guarded(&world, 1. / 60., false)
            .unwrap();
        let mut bodies = owner.bodies(&mut game);
        assert_eq!(bodies.keys(), [None, None]);
        let mut frame = input(bodies.game(), &edges, &mut invisible);
        frame.density.graphics = 0.;
        let receipt = bridge
            .step_traffic_owned_with_people(
                &drive,
                &world,
                &mut traffic,
                &motion,
                &bodies,
                &mut frame,
                crowd.pre_traffic(),
                &mut || 0.5,
                &mut |_| true,
            )
            .unwrap();
        assert!(receipt.updated);
        let mut foreground = 0;
        traffic
            .frozen_body_circles([0., 0.], 200., &mut |key, _| {
                foreground += usize::from(key == native_traffic::BodyKey::Foreground);
                Ok(())
            })
            .unwrap();
        assert_eq!(foreground, 0);
        assert!(
            crowd
                .update_owned_before_contacts(
                    &walk,
                    None,
                    None,
                    &world,
                    &bodies,
                    &traffic,
                    &motion,
                    1. / 60.,
                    true,
                    1.,
                    false,
                    &mut || 0.7,
                    &mut |_, _| true
                )
                .unwrap()
                .updated
        );
        bridge
            .collide_owned_without_cycles(&mut motion, &mut traffic, &mut bodies, &world)
            .unwrap();
        bridge
            .refresh_poses_owned(&motion, &mut traffic, &mut bodies, &world)
            .unwrap();
    }
    crowd.refresh(&world).unwrap();
    assert!(crowd.fault().is_none());
    assert_eq!(crowd.step_sequence(), 3);
    assert!(ids.is_live(person));
    assert_eq!(crowd.poses()[0].id, person);
    assert_eq!(crowd.poses()[0].appearance, look);
    assert!(owner.body(&game, Key::Foreground).is_none());
    assert_eq!(serde_json::to_value(&game.car).unwrap(), car);
    assert_eq!(serde_json::to_value(&game.car_support).unwrap(), support);
    // Same-lifetime invalid occupied absence remains a refusal before RNG/step.
    game.driving = true;
    let bodies = owner.bodies(&mut game);
    assert!(
        crowd
            .update_owned_before_contacts(
                &walk,
                None,
                None,
                &world,
                &bodies,
                &traffic,
                &motion,
                1. / 60.,
                true,
                1.,
                false,
                &mut || panic!("invalid absent driver RNG"),
                &mut |_, _| true
            )
            .is_err()
    );
    assert_eq!(crowd.step_sequence(), 3);
}
