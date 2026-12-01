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
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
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

#[test]
fn owned_city_control_and_original_hatch_share_one_hash_and_contact_without_identity_alias() {
    use native_motion::Key;
    use native_player_vehicle::NativePlayerVehicle;
    use native_traffic::VehicleAdmission;
    use sop_core::{support::Support, traffic::CityVehicle, two_wheel::Kind};
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut game = Game::default();
    game.car = Car::new(0., 0., 0.);
    game.refresh_support(&Flat);
    let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut offscreen = |_, _| false;
    let mut f = input(&game, &[], &mut offscreen, false);
    f.density.graphics = 0.;
    traffic
        .initialize(&graph, &Flat, &mut f, &mut || 0.5, &mut |_| true)
        .unwrap();
    let mut support = Support::default();
    support.track(&Flat, 2., 0.);
    let vehicle = CityVehicle::from_restored_cycle(
        graph.budget(),
        &ids,
        Car::from_two_wheel(Kind::Bike, 2., 0., std::f64::consts::PI).unwrap(),
        support,
        "#123456",
    )
    .unwrap();
    let id = vehicle.id();
    let mut motion = NativeMotion::new(Default::default()).unwrap();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    player.take_control(&mut game, transfer, &motion).unwrap();
    game.car.vx = -6.;
    player.advance_parked(&mut game, &Flat, 1. / 60.).unwrap();
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    let mut bridge = NativeMotionBridge::new().unwrap();
    let mut bodies = player.bodies(&mut game);
    let mut f = input(bodies.game(), &[], &mut offscreen, false);
    f.density.graphics = 0.;
    let receipt = bridge
        .step_traffic_owned_with_vehicles(
            &graph,
            &Flat,
            &mut traffic,
            &motion,
            &bodies,
            &mut f,
            &[],
            &mut || 0.5,
            VehicleAdmission {
                wardrobe: Default::default(),
                spare_ejections: 7,
            },
            &mut |_| false,
        )
        .unwrap();
    assert!(receipt.updated);
    let mut keys = Vec::new();
    traffic
        .frozen_cars_near([0., 0.], 8., &mut |key| {
            keys.push(key);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        keys.iter().filter(|k| **k == BodyKey::Foreground).count(),
        1
    );
    assert_eq!(keys.iter().filter(|k| **k == BodyKey::City(id)).count(), 1);
    // Same generic source active/standing algorithms. This CPU ownership check
    // does not claim rider assets, GPU readiness or source full-world providers.
    struct Effects;
    impl native_motion::CycleEffects for Effects {
        fn preflight(&mut self, _: Key, _: &Car) -> Result<(), native_motion::Error> {
            panic!("SELF is not an NPC shunt");
        }
        fn throw_rider(
            &mut self,
            _: Key,
            _: &mut Car,
            _: [f64; 2],
            _: u8,
        ) -> Result<(), native_motion::Error> {
            panic!("SELF must not create Crowd actors");
        }
    }
    motion
        .collide_owned(
            &mut bodies,
            &mut TestAccess(&mut traffic),
            &Flat,
            &mut Effects,
        )
        .unwrap();
    motion
        .collide_standing_owned(
            &mut bodies,
            &mut TestAccess(&mut traffic),
            &Flat,
            &mut Effects,
        )
        .unwrap();
    assert_eq!(motion.events().len(), 1);
    let event = motion.events()[0];
    assert_eq!((event.a, event.b), (Key::City(id), Key::Foreground));
    assert!(event.detached.is_none());
    assert_eq!(bodies.game().collisions, 1);
    bridge
        .refresh_poses_owned(&motion, &mut traffic, &mut bodies, &Flat)
        .unwrap();
    assert!(bridge.retained_transform(Key::Foreground).is_some());
    assert!(bridge.retained_transform(Key::City(id)).is_some());
    assert!(bridge.loose_poses().is_empty() && bridge.loose_cycle_poses().is_empty());
    assert!(motion.loose().is_empty() && ids.is_live(id));
}
struct TestAccess<'a>(&'a mut NativeTraffic);
impl native_motion::TrafficAccess for TestAccess<'_> {
    fn candidates(
        &self,
        p: [f64; 2],
        r: f64,
        out: &mut native_motion::Candidates,
    ) -> Result<(), native_motion::Error> {
        self.0
            .frozen_cars_near(p, r, &mut |k| {
                out.push(match k {
                    BodyKey::Foreground => native_motion::Key::Foreground,
                    BodyKey::City(id) => native_motion::Key::City(id),
                })
                .map_err(|_| sop_core::network::NetworkError::Limit("test keys"))
            })
            .map_err(|_| native_motion::Error::Provider)
    }
    fn vehicle(
        &self,
        id: sop_core::city_identity::CityActorId,
    ) -> Option<&sop_core::traffic::CityVehicle> {
        self.0.vehicle(id)
    }
    fn vehicle_mut(
        &mut self,
        id: sop_core::city_identity::CityActorId,
    ) -> Option<&mut sop_core::traffic::CityVehicle> {
        self.0.vehicle_mut(id)
    }
    fn take_for_shunt(
        &mut self,
        id: sop_core::city_identity::CityActorId,
    ) -> Option<sop_core::traffic::CityVehicle> {
        self.0.take_for_shunt(id)
    }
}
impl native_motion::StandingTrafficAccess for TestAccess<'_> {
    fn traffic_actors(
        &self,
        out: &mut native_motion::Candidates,
    ) -> Result<(), native_motion::Error> {
        for a in self.0.agents() {
            out.push(native_motion::Key::City(a.vehicle().id()))?;
        }
        Ok(())
    }
    fn resting_circles(
        &self,
        p: [f64; 2],
        r: f64,
        out: &mut native_motion::StandingCircles,
    ) -> Result<(), native_motion::Error> {
        self.0
            .frozen_resting_circles(p, r, &mut |body, point, radius| {
                out.push(native_motion::StandingCircle {
                    body: match body {
                        BodyKey::Foreground => native_motion::Key::Foreground,
                        BodyKey::City(id) => native_motion::Key::City(id),
                    },
                    point,
                    radius,
                })
                .map_err(|_| sop_core::network::NetworkError::Limit("test circles"))
            })
            .map_err(|_| native_motion::Error::Provider)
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
    ordinary_contact("hatch", 16., 0.3, false);
}
#[test]
fn actual_ordinary_van_contact_release_allows_same_lease_source_approach_only_after_completion() {
    ordinary_contact("van", 10., 1.4, true);
}
fn ordinary_contact(kind: &str, speed: f64, offset: f64, expect_empty: bool) {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == kind && c["mode"] == "ordinary")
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
    let status = traffic.status();
    let row = &status["profiles"][0];
    let v = traffic.vehicle(id).unwrap();
    assert_eq!(row["id"], serde_json::to_value(id).unwrap());
    assert_eq!(
        row["class"],
        serde_json::to_value(v.car.four_wheel().unwrap().class).unwrap()
    );
    assert_eq!(
        row["variant"],
        serde_json::to_value(&v.car.four_wheel().unwrap().variant).unwrap()
    );
    assert_eq!(row["supported_player_four_wheel"], expect_empty);
    if expect_empty {
        use native_player_vehicle::{Error, NativePlayerVehicle};
        use sop_core::crowd::Look;
        let v = traffic.vehicle(id).unwrap();
        assert!(!v.has_empty_cabin());
        let mut foot = Game::default();
        let door = v.car.interaction_geometry.doors[0];
        [foot.walker.x, foot.walker.y] = v.car.interaction_vehicle().beside(door, 0.55);
        foot.refresh_support(&Flat);
        let mut player = NativePlayerVehicle::default();
        player.prepare_original(&mut foot, &Flat).unwrap();
        assert_eq!(
            player
                .try_interact_loose_with_cabins(
                    &mut foot,
                    &mut motion,
                    &traffic,
                    &Flat,
                    &[],
                    Look::SOURCE_SELF,
                    &mut |_| true
                )
                .unwrap_err(),
            Error::Occupied
        );
        assert!(traffic.vehicle(id).is_some());
        assert!(motion.loose().is_empty());
        assert_eq!(motion.reserved_returns(), 0);
    }
    game.driving = true;
    game.car = Car::new(original.x - 3.2, original.y - offset, 0.);
    game.car.vx = speed;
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
    assert_eq!(motion.loose()[0].vehicle().has_empty_cabin(), expect_empty);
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
    if expect_empty {
        use native_player_vehicle::{CabinAction, CabinProgress, Error, NativePlayerVehicle};
        use sop_core::{crowd::Look, vehicle::FourWheelClass};
        let vehicle = motion.loose()[0].vehicle();
        assert_eq!(vehicle.car.four_wheel().unwrap().class, FourWheelClass::Van);
        assert!(
            vehicle.car.damage_state().unwrap().blows().is_empty(),
            "actual oblique source contact needs no deformation bypass"
        );
        // Stop the original body with normal Physical inputs before its safe
        // exit branch. The released actor continues its real loose coast.
        for _ in 0..180 {
            if game.car.speed() <= 2. {
                break;
            }
            game.tick(
                &Flat,
                Controls {
                    throttle: -1.,
                    handbrake: true,
                    ..Default::default()
                },
                1. / 60.,
            );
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
        }
        assert!(game.interact_quick(&Flat));
        assert!(!game.driving);
        // CPU geometry fixture: stand at the ACTUAL released body's authored
        // driver door. No body/lease/vacancy is spawned, reset or fabricated.
        let vehicle = motion.loose()[0].vehicle();
        let door = vehicle.car.interaction_geometry.doors[0];
        [game.walker.x, game.walker.y] = vehicle.car.interaction_vehicle().beside(door, 0.55);
        game.walker_support
            .track(&Flat, game.walker.x, game.walker.y);
        let mut player = NativePlayerVehicle::default();
        player.prepare_original(&mut game, &Flat).unwrap();
        assert_eq!(
            player
                .try_interact_loose_with_cabins(
                    &mut game,
                    &mut motion,
                    &traffic,
                    &Flat,
                    &[],
                    Look::SOURCE_SELF,
                    &mut |_| false
                )
                .unwrap_err(),
            Error::Unready
        );
        assert_eq!(motion.loose()[0].vehicle().id(), id);
        assert_eq!(motion.reserved_returns(), 0);
        // Owner-only CPU admission; actual GPU/cabin readiness remains the
        // existing application callback, not a new Ready capability here.
        let action = player
            .try_interact_loose_with_cabins(
                &mut game,
                &mut motion,
                &traffic,
                &Flat,
                &[],
                Look::SOURCE_SELF,
                &mut |_| true,
            )
            .unwrap();
        assert!(matches!(action, CabinAction::Progress(CabinProgress::Entering(x)) if x == id));
        assert_eq!(player.controlled_key(), native_motion::Key::City(id));
        assert!(game.boarding.active());
        assert_eq!(motion.reserved_returns(), 1);
        assert!(motion.loose().is_empty());
        assert!(
            matches!(player.interact_owned_cabin(&mut game, &mut motion, &Flat).unwrap(), CabinAction::Progress(CabinProgress::Returned{id:x,cancelled:true}) if x == id)
        );
        assert_eq!(motion.loose()[0].vehicle().id(), id);
        assert!(motion.loose()[0].vehicle().has_empty_cabin());
        assert_eq!(motion.reserved_returns(), 0);
        assert!(ids.is_live(id));
    }
    drop(motion);
    assert_eq!(ids.available(), 1024);
}
#[test]
fn real_native_ai_impacts_foreground_parked_car_through_the_second_pass() {
    standing_contact("hatch", false);
}
#[test]
fn actual_ordinary_van_standing_contact_seals_only_completed_same_lease_release() {
    standing_contact("van", true);
}
fn standing_contact(kind: &str, expect_empty: bool) {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let c = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == kind && c["mode"] == "ordinary")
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
    if expect_empty {
        use native_motion_bridge::cycles;
        use sop_core::{crowd::Wardrobe, network::WalkGraph};
        let walk = WalkGraph::with_budget(graph.budget().clone());
        let mut crowd =
            native_crowd::NativeCrowd::new_with_capacity(&walk, ids.clone(), 0, 8).unwrap();
        let mut state = cycles::NativeCycleContacts::new(graph.budget()).unwrap();
        let mut called = false;
        bridge
            .collide_owned_with_cycles_after_bags(
                &mut motion,
                &mut traffic,
                &mut game,
                &Flat,
                &mut state,
                &mut cycles::Inputs {
                    crowd: &mut crowd,
                    graph: &walk,
                    wardrobe: Wardrobe::default(),
                    random: &mut random,
                    ready: &mut |_| false,
                },
                |_, host, traffic, motion| {
                    called = true;
                    assert!(!host.driving);
                    assert_eq!(host.car.x, before);
                    assert!(traffic.vehicle(p.id).is_some());
                    assert_eq!(motion.counters().standing_resolved, 0);
                    assert!(motion.events().is_empty());
                    Ok(())
                },
            )
            .unwrap();
        assert!(called);
        assert!(state.events().is_empty());
    } else {
        bridge
            .collide(&mut motion, &mut traffic, &mut game, &Flat)
            .unwrap();
    }
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert!(game.car.x > before);
    assert!(game.car.vx > 0.);
    assert!(!game.car.damage_state().unwrap().undamaged());
    assert_eq!(motion.counters().standing_resolved, 1);
    assert_eq!(motion.loose().len(), 1);
    assert_eq!(motion.loose()[0].vehicle().has_empty_cabin(), expect_empty);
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

#[test]
fn actual_loose_door_clock_refreshes_same_id_picture_and_owned_handoff() {
    use native_player_vehicle::NativePlayerVehicle;
    use sop_core::{
        crowd::Look,
        support::Support,
        traffic::CityVehicle,
        vehicle::{self, BodyStyle, FourWheelClass},
    };
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let profile = vehicle::profiles()
        .find(|p| {
            p.class == FourWheelClass::Sedan
                && p.body_style == BodyStyle::Default
                && p.variant.as_ref().is_some_and(|v| v.id == "sedan")
        })
        .unwrap();
    let car = Car::from_profile(profile, 10., 20., 0.).unwrap();
    let mut support = Support::default();
    support.track(&Flat, car.x, car.y);
    let mut vehicle =
        CityVehicle::from_restored_four_wheel(graph.budget(), &ids, car, support, "#123456")
            .unwrap();
    let id = vehicle.id();
    vehicle.car.open_door(1, true);
    vehicle.car.swing_doors(0.1);
    vehicle.car.open_door(1, false);
    let mut motion = NativeMotion::new(Default::default()).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    motion.return_controlled(transfer).unwrap();
    let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut bridge = NativeMotionBridge::new().unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    let transform = bridge.loose_poses()[0].transform;
    assert!(bridge.loose_poses()[0].wheel_picture.unwrap().doors[0] > 0.);
    let mut shut = Vec::new();
    motion
        .advance_loose_doors(0.2, &mut |e| shut.push(e))
        .unwrap();
    assert_eq!(shut.len(), 1);
    assert_eq!(shut[0].key, native_motion::Key::City(id));
    assert_eq!([shut[0].x, shut[0].y], [10., 20.]);
    assert_eq!(shut[0].count, 1);
    motion
        .advance_loose_doors(1., &mut |e| shut.push(e))
        .unwrap();
    assert_eq!(shut.len(), 1);
    bridge.refresh_loose_wheel_pictures(&motion).unwrap();
    assert_eq!(bridge.loose_poses()[0].id, id);
    assert_eq!(
        bridge.loose_poses()[0].wheel_picture.unwrap().doors,
        [0.; 4]
    );
    assert_eq!(
        bridge.loose_poses()[0].transform.render_matrix(),
        transform.render_matrix()
    );
    let mut game = Game::default();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let transfer = motion.take_for_control(id).unwrap();
    player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap();
    bridge
        .refresh_loose_wheel_pictures_owned(&motion, &player.bodies(&mut game))
        .unwrap();
    assert!(bridge.loose_poses().is_empty());
    let parked = player.parked_mut().unwrap();
    parked.car.open_door(1, true);
    parked.car.swing_doors(0.1);
    parked.car.open_door(1, false);
    player
        .advance_parked_doors(0.2, &mut |e| shut.push(e))
        .unwrap();
    assert_eq!(shut.len(), 2);
    assert_eq!(shut[1].key, native_motion::Key::Foreground);
    assert_eq!(shut[1].count, 1);
    assert!(ids.is_live(id));
    assert_eq!(player.controlled_key(), native_motion::Key::City(id));
}
