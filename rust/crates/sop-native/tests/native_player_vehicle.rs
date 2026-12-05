// Ownership-only CPU checks, not a live interaction/render/save admission.
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/recovery.rs"]
mod recovery;
use native_motion::Key;
use native_player_vehicle::{Error, NativePlayerVehicle};
use native_traffic::{Candidates, Density, Frame, NativeTraffic, Profile, VehicleAdmission};
use sop_core::{
    city_identity::CityIds,
    driving::Car,
    network::{DriveGraph, GraphBudget, GraphLimits},
    play::{Game, Ground},
    support::Support,
    traffic::{CityVehicle, traffic_wanted},
    two_wheel::Kind,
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
fn taken_keeps_only_actual_in_car_body_and_retains_city_lease_through_proxy_removal() {
    use native_player_vehicle::Retired;
    let mut graph=DriveGraph::default();
    let _batch=graph.add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap()).unwrap();
    let ids=CityIds::new(graph.budget(),1024).unwrap();
    let mut game=Game::default();
    let mut player=NativePlayerVehicle::default();
    let mut motion=native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut none=player.keep_if_driving(4,&game).unwrap();
    assert!(none.is_none());
    assert!(matches!(player.retire_kept(4,&game,&mut motion,&mut none).unwrap(),Retired::None));
    assert!(player.original_present());
    player.prepare_original(&mut game,&Flat).unwrap();
    game.driving=true;
    let mut original=player.keep_if_driving(4,&game).unwrap();
    assert_eq!(original.as_ref().unwrap().key(),Key::Foreground);
    game.driving=false;
    let before=serde_json::to_value(&game).unwrap();
    let mut foreign=NativePlayerVehicle::default();
    assert!(foreign.retire_kept(4,&game,&mut motion,&mut original).is_err());
    assert!(player.retire_kept(5,&game,&mut motion,&mut original).is_err());
    assert!(original.is_some() && player.original_present());
    let proof=player.retire_kept(4,&game,&mut motion,&mut original).unwrap();
    let Retired::Original(proof)=proof else {panic!("actual original proof")};
    assert_eq!(proof.epoch(),4); assert_eq!(proof.key(),Key::Foreground);
    assert!(proof.owns(&player)); assert!(!proof.owns(&foreign));
    assert!(!player.current_present());
    assert!(!player.original_omitted());
    assert!(player.retired_original_pose().is_some());
    assert!(player.body(&game,Key::Foreground).is_none());
    assert_eq!(serde_json::to_value(&game).unwrap(),before);
    assert!(original.is_none());
    let support=serde_json::to_value(&game.car_support).unwrap();let car=serde_json::to_value(&game.car).unwrap();
    player.refresh_support(&mut game,&Flat);assert_eq!(player.advance_car_presentation(&mut game,0.2),0);
    assert_eq!(serde_json::to_value(&game.car_support).unwrap(),support);assert_eq!(serde_json::to_value(&game.car).unwrap(),car);
    // A genuinely fresh Source startup is a new present owner, never inferred
    // absent from the source occupied-car field being null.
    let mut player=NativePlayerVehicle::default();
    let vehicle=source_vehicle(&graph,&ids); let id=vehicle.id();
    let transfer=motion.reserve_control_return(vehicle).unwrap();
    player.take_control(&mut game,transfer,&motion).unwrap();
    let mut city=player.keep_if_driving(6,&game).unwrap();
    let transfer=player.release_control(&mut game,&motion).unwrap();
    motion.return_controlled(transfer).unwrap();
    let hatch=serde_json::to_value(&game.car).unwrap();
    let mut foreign_motion=native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    assert!(player.retire_kept(6,&game,&mut foreign_motion,&mut city).is_err());
    assert!(city.is_some() && motion.vehicle(id).is_some() && ids.is_live(id));
    let retired=player.retire_kept(6,&game,&mut motion,&mut city).unwrap();
    let Retired::City(retired)=retired else {panic!("actual city proof")};
    assert_eq!(retired.key(),Key::City(id)); assert_eq!(retired.epoch(),6);
    assert_eq!(retired.vehicle().id(),id);
    assert!(motion.vehicle(id).is_none());
    assert!(ids.is_live(id)); // actual lease still held for registry/proxy teardown
    assert!(player.original_present());
    assert_eq!(serde_json::to_value(&game.car).unwrap(),hatch);
    drop(retired); assert!(!ids.is_live(id));
}
fn fixture() -> serde_json::Value {
    serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/cycle_admission.json"
    ))
    .unwrap()
}
fn source_vehicle(graph: &DriveGraph, ids: &CityIds) -> CityVehicle {
    let f = fixture();
    let case = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "bike")
        .unwrap();
    let game = Game::default();
    let edges = [graph.edges()[0].clone()];
    let mut offscreen = |_, _| false;
    let mut n = 0;
    let mut random = || {
        let r = case["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        r
    };
    let mut traffic = NativeTraffic::new(graph, ids.clone(), Default::default()).unwrap();
    traffic
        .initialize_vehicles(
            graph,
            &Flat,
            &mut Frame {
                game: &game,
                dt: 1. / 60.,
                clock: 0.,
                density: Density {
                    graphics: 1. / f64::from(traffic_wanted(0.).unwrap()),
                    country: 1.,
                    quiet: false,
                },
                edges: Candidates::Ready(&edges),
                offscreen: &mut offscreen,
                profile: Profile::NativeKnownActors,
            },
            &mut random,
            VehicleAdmission {
                wardrobe: Default::default(),
                spare_ejections: 7,
            },
            &mut |_| true,
        )
        .unwrap();
    let id = traffic.agents()[0].vehicle().id();
    traffic.take_for_shunt(id).unwrap()
}
#[test]
fn real_owner_parts_keep_lease_paint_budget_and_current_body_until_rejoined() {
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let vehicle = source_vehicle(&graph, &ids);
    let id = vehicle.id();
    let paint = vehicle.paint().to_owned();
    let usage = graph.budget().usage();
    let (mut car, mut support, owner) = vehicle.into_parts();
    assert_eq!(owner.id(), id);
    assert_eq!(owner.paint(), paint);
    assert!(ids.is_live(id));
    assert_eq!(ids.available(), 1023);
    assert_eq!(graph.budget().usage().bytes, usage.bytes);
    assert_eq!(graph.budget().usage().points, usage.points);
    car.x += 3.;
    support.height = Some(2.);
    let x = car.x;
    let joined = owner.join(car, support);
    assert_eq!(joined.id(), id);
    assert_eq!(joined.car.x, x);
    assert_eq!(joined.support.height, Some(2.));
    assert_eq!(graph.budget().usage().bytes, usage.bytes);
    assert_eq!(graph.budget().usage().points, usage.points);
    drop(joined);
    assert!(!ids.is_live(id));
    assert_eq!(ids.available(), 1024);
    assert!(graph.budget().usage().bytes < usage.bytes);
}
#[test]
fn controlled_role_follows_city_body_and_real_parked_hatch_survives_roundtrip() {
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut game = Game::default();
    let hatch = serde_json::to_value(&game.car).unwrap();
    let mut player = NativePlayerVehicle::default();
    assert!(!player.controls(&game, Key::Foreground));
    let vehicle = source_vehicle(&graph, &ids);
    let id = vehicle.id();
    let paint = vehicle.paint().to_owned();
    let cycle_x = vehicle.car.x;
    player.take_unreserved_control(&mut game, vehicle).unwrap();
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(player.city_id(), Some(id));
    assert_eq!(player.city_paint(), Some(paint.as_str()));
    assert!(player.controls(&game, Key::City(id)));
    assert!(!player.controls(&game, Key::Foreground));
    assert_eq!(game.car.x, cycle_x);
    assert_eq!(
        serde_json::to_value(&player.parked().unwrap().car).unwrap(),
        hatch
    );
    assert_eq!(player.body(&game, Key::City(id)).unwrap().0.x, cycle_x);
    assert!(
        player
            .body(&game, Key::Foreground)
            .unwrap()
            .0
            .two_wheel()
            .is_none()
    );
    let other = source_vehicle(&graph, &ids);
    let other_id = other.id();
    let rejected = player
        .take_unreserved_control(&mut game, other)
        .unwrap_err();
    assert_eq!(rejected.error, Error::AlreadyControlled);
    assert_eq!(rejected.vehicle.id(), other_id);
    assert!(ids.is_live(id) && ids.is_live(other_id));
    drop(rejected);
    assert_eq!(ids.available(), 1023);
    game.car.x += 7.;
    player.parked_mut().unwrap().car.x += 2.;
    let parked_x = player.parked().unwrap().car.x;
    game.driving = false;
    assert!(matches!(
        player.release_unreserved_control(&mut game),
        Err(Error::NotControlled)
    ));
    assert_eq!(player.city_id(), Some(id));
    assert!(ids.is_live(id));
    game.driving = true;
    let returned = player.release_unreserved_control(&mut game).unwrap();
    assert_eq!(returned.id(), id);
    assert_eq!(returned.paint(), paint);
    assert_eq!(returned.car.x, cycle_x + 7.);
    assert_eq!(game.car.x, parked_x);
    assert!(player.parked().is_none());
    assert!(!game.driving);
    assert_eq!(player.controlled_key(), Key::Foreground);
    assert!(ids.is_live(id));
    drop(returned);
    assert_eq!(ids.available(), 1024);
}
#[test]
fn restored_true_cycles_validate_before_budget_or_identity_then_adopt_once() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 1).unwrap();
    let baseline = budget.usage().bytes;
    for kind in [Kind::Bike, Kind::Moto] {
        for paint in ["red", "#12345678", "#12q456", ""] {
            let car = Car::from_two_wheel(kind, 1., 2., 0.3).unwrap();
            assert!(
                CityVehicle::from_restored_cycle(&budget, &ids, car, Support::default(), paint)
                    .is_err()
            );
            assert_eq!(ids.available(), 1);
            assert_eq!(budget.usage().bytes, baseline);
        }
        let mut bad = Car::from_two_wheel(kind, 1., 2., 0.3).unwrap();
        bad.vx = 1.;
        assert!(
            CityVehicle::from_restored_cycle(&budget, &ids, bad, Support::default(), "#aBc123")
                .is_err()
        );
        let mut support = Support::default();
        support.height = Some(f64::NAN);
        assert!(
            CityVehicle::from_restored_cycle(
                &budget,
                &ids,
                Car::from_two_wheel(kind, 1., 2., 0.3).unwrap(),
                support,
                "#aBc123"
            )
            .is_err()
        );
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, baseline);
        let mut car = Car::from_two_wheel(kind, 1., 2., 0.3).unwrap();
        car.damage = 2.25;
        car.courier = Some(sop_core::driving::CourierColour::Green.into());
        CityVehicle::validate_restored_cycle(&car, &Support::default(), "#aBc123").unwrap();
        let vehicle =
            CityVehicle::from_restored_cycle(&budget, &ids, car, Support::default(), "#aBc123")
                .unwrap();
        let id = vehicle.id();
        assert!(ids.is_live(id));
        assert_eq!(ids.available(), 0);
        assert_eq!(vehicle.paint(), "#aBc123");
        assert_eq!(
            vehicle.car.kind(),
            sop_core::driving::VehicleKind::TwoWheel(kind)
        );
        assert_eq!(vehicle.car.damage, 2.25);
        assert_eq!(
            vehicle.car.courier,
            Some(sop_core::driving::CourierColour::Green.into())
        );
        let charged = budget.usage().bytes;
        assert_eq!(charged, baseline + 8192 + 64);
        assert!(
            CityVehicle::from_restored_cycle(
                &budget,
                &ids,
                Car::from_two_wheel(kind, 0., 0., 0.).unwrap(),
                Support::default(),
                "#123456"
            )
            .is_err()
        );
        assert_eq!(budget.usage().bytes, charged);
        let (car, support, owner) = vehicle.into_parts();
        assert_eq!(owner.paint(), "#aBc123");
        let joined = owner.join(car, support);
        assert_eq!(joined.id(), id);
        drop(joined);
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, baseline);
    }
    let tight = GraphBudget::new(GraphLimits {
        bytes: 512,
        ..Default::default()
    });
    assert!(
        CityVehicle::from_restored_cycle(
            &tight,
            &ids,
            Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap(),
            Support::default(),
            "#123456"
        )
        .is_err()
    );
    assert_eq!(tight.usage().bytes, 0);
    assert_eq!(ids.available(), 1);
    assert!(
        CityVehicle::from_restored_cycle(
            &budget,
            &ids,
            Car::new(0., 0., 0.),
            Support::default(),
            "#123456"
        )
        .is_err()
    );
    assert_eq!(budget.usage().bytes, baseline);
}
#[test]
fn production_control_requires_same_motion_return_capacity_before_either_body_moves() {
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut motion = native_motion::NativeMotion::with_graph(native_motion::Limits {
        loose: 1,
        ..Default::default()
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    let mut foreign = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let vehicle = source_vehicle(&graph, &ids);
    let id = vehicle.id();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    assert_eq!(motion.reserved_returns(), 1);
    let spare = source_vehicle(&graph, &ids);
    let spare_id = spare.id();
    let rejected = motion.reserve_control_return(spare).unwrap_err();
    assert!(matches!(rejected.error, native_motion::Error::Limit));
    assert_eq!(rejected.vehicle.id(), spare_id);
    assert!(ids.is_live(spare_id));
    drop(rejected);
    let mut game = Game::default();
    let before = serde_json::to_value(&game).unwrap();
    let mut player = NativePlayerVehicle::default();
    let rejected = player
        .take_control(&mut game, transfer, &foreign)
        .unwrap_err();
    assert_eq!(rejected.error, Error::Reservation);
    assert_eq!(serde_json::to_value(&game).unwrap(), before);
    assert!(ids.is_live(id));
    player
        .take_control(&mut game, rejected.transfer, &motion)
        .unwrap();
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(player.return_reservation().unwrap().id(), id);
    game.car.x += 4.;
    let current_x = game.car.x;
    assert!(matches!(
        player.release_control(&mut game, &foreign),
        Err(Error::Reservation)
    ));
    assert_eq!(game.car.x, current_x);
    assert!(player.controls(&game, Key::City(id)));
    let returned = player.release_control(&mut game, &motion).unwrap();
    assert!(!game.driving);
    let rejected = foreign.return_controlled(returned).unwrap_err();
    assert!(matches!(rejected.error, native_motion::Error::Provider));
    assert!(motion.loose().is_empty() && foreign.loose().is_empty());
    assert_eq!(motion.reserved_returns(), 1);
    motion.return_controlled(rejected.transfer).unwrap();
    assert_eq!(motion.reserved_returns(), 0);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert_eq!(motion.loose()[0].vehicle().car.x, current_x);
    let transfer = motion.take_for_control(id).unwrap();
    assert!(motion.loose().is_empty());
    assert_eq!(motion.reserved_returns(), 1);
    // Refused live mount retains the same body/token; return it, never reroll or
    // drop the registered actor as a failed pending mount.
    game.driving = true;
    let rejected = player
        .take_control(&mut game, transfer, &motion)
        .unwrap_err();
    assert_eq!(rejected.error, Error::InvalidGame);
    motion.return_controlled(rejected.transfer).unwrap();
    assert!(ids.is_live(id));
    drop(motion);
    assert!(!ids.is_live(id));
    // A cold candidate cancelled BEFORE registration retires only that new
    // candidate and releases its actual reserved capacity.
    let candidate = source_vehicle(&graph, &ids);
    let id = candidate.id();
    let transfer = foreign.reserve_control_return(candidate).unwrap();
    drop(transfer);
    assert_eq!(foreign.reserved_returns(), 0);
    assert!(!ids.is_live(id));
    assert_eq!(ids.available(), 1024);
}

#[test]
fn real_original_body_holds_locally_and_resumes_without_blocking_controlled_cycle() {
    use native_motion::HostBodies;
    struct Local;
    impl Ground for Local {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, x: f64, _: f64) -> bool {
            x > -50.
        }
    }
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(fixture()["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut player = NativePlayerVehicle::default();
    let mut game = Game::default();
    game.car.x = -100.;
    player.prepare_original(&mut game, &Flat).unwrap();
    let original = player.retained_transform(Key::Foreground).unwrap();
    let mut vehicle = source_vehicle(&graph, &ids);
    vehicle.car.x = 0.;
    vehicle.car.y = 0.;
    vehicle.support.track(&Flat, 0., 0.);
    let id = vehicle.id();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    player.take_control(&mut game, transfer, &motion).unwrap();
    player.advance_parked(&mut game, &Local, 1. / 60.).unwrap();
    assert!(player.parked().unwrap().held());
    assert_eq!(
        player
            .retained_transform(Key::Foreground)
            .unwrap()
            .render_matrix(),
        original.render_matrix()
    );
    assert_eq!(
        player.bodies(&mut game).active_keys(),
        [Some(Key::City(id)), None]
    );
    let options = player.play_options(Default::default());
    assert!(game.step_ready_with_options(&Local, 1. / 60., options));
    let returned = player.release_control(&mut game, &motion).unwrap();
    motion.return_controlled(returned).unwrap();
    assert!(game.step_ready_with_options(&Local, 1. / 60., options));
    assert!(game.car_held);
    player.advance_parked(&mut game, &Flat, 1. / 60.).unwrap();
    assert!(!game.car_held);
    assert_eq!(
        player.bodies(&mut game).active_keys(),
        [None, Some(Key::Foreground)]
    );
    player.advance_parked(&mut game, &Flat, 1. / 60.).unwrap();
    assert_eq!(player.bodies(&mut game).active_keys(), [None, None]);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert!(ids.is_live(id));
}

#[test]
fn actual_source_immediate_seat_exit_and_self_throw_match_without_npc_appearance_or_actor() {
    use native_player_vehicle::ExitCause;
    use sop_core::{crowd::Look, support::Hint, two_wheel::Fall};
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/cycle-seat.json")).unwrap();
    assert_eq!(
        Look::SOURCE_SELF.hex,
        ["shirt", "trousers", "skin", "hair"].map(|key| u32::from_str_radix(
            &f["selfLook"][key].as_str().unwrap()[1..],
            16
        )
        .unwrap())
    );
    assert_eq!(
        Look::SOURCE_SELF.sleeves,
        f["selfLook"]["sleeves"].as_bool().unwrap()
    );
    struct World {
        level: i32,
        wall: String,
    }
    impl Ground for World {
        fn height(&self, x: f64, y: f64) -> f64 {
            2. + 0.03 * x + 0.02 * y
        }
        fn solid(&self, _: f64, y: f64) -> bool {
            self.wall == "both" || self.wall == "left" && y > 3.1
        }
        fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
            if l == 2 {
                3.
            } else if l == 0 {
                self.height(x, y)
            } else {
                f64::NAN
            }
        }
        fn each_level(&self, _: f64, _: f64, v: &mut dyn FnMut(i32, f64)) {
            if self.level == 2 {
                v(2, 3.);
            }
        }
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 2e-10, "{a} != {b}");
    }
    for case in f["cases"].as_array().unwrap() {
        let input = &case["input"];
        let level = input["level"].as_i64().unwrap() as i32;
        let world = World {
            level,
            wall: input["wall"].as_str().unwrap_or("").into(),
        };
        let kind = if input["kind"] == "bike" {
            Kind::Bike
        } else {
            Kind::Moto
        };
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let mut support = Support::default();
        support.hint = Some(Hint::Number(level));
        support.track(&world, 2., 3.);
        let vehicle = CityVehicle::from_restored_cycle(
            &budget,
            &ids,
            {let mut car=Car::from_two_wheel(kind,2.,3.,0.4).unwrap();car.courier=Some(sop_core::driving::CourierColour::Pink.into());car},
            support,
            "#123456",
        )
        .unwrap();
        let id = vehicle.id();
        let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let mut transfer = motion.reserve_control_return(vehicle).unwrap();
        let mut value = serde_json::to_value(&transfer.vehicle().car).unwrap();
        value["two_state"]["lean"] = (-0.3).into();
        if input["tip"] == true {
            value["two_state"]["tipped"] = (-1).into();
        }
        transfer.vehicle_mut().car = serde_json::from_value(value).unwrap();
        transfer.vehicle_mut().car.rider_seed = Some(104729);
        let speed = input["speed"].as_f64().unwrap();
        transfer.vehicle_mut().car.vx = speed * 0.4_f64.cos();
        transfer.vehicle_mut().car.vy = speed * 0.4_f64.sin();
        let mut game = Game::default();
        game.car.x = 100.;
        game.walker.x = 2.;
        game.walker.y = 4.;
        game.walker.perch = 0.4;
        let mut player = NativePlayerVehicle::default();
        player.prepare_original(&mut game, &Flat).unwrap();
        player
            .adopt_restored(&mut game, transfer, &motion, &world, Look::SOURCE_SELF)
            .unwrap();
        let mut carried=sop_core::driving::cycle::bags::Carried::default();
        let expected_colour=if kind==Kind::Moto{let c=sop_core::driving::cycle::bags::BagColour::Parcel;carried.carry(Some(c));c}else{sop_core::driving::CourierColour::Pink.into()};
        player.source_box_after_mount(&mut game,&mut carried).unwrap();
        assert_eq!(game.car.courier,Some(expected_colour));assert_eq!(carried.carried(),Some(expected_colour));
        assert_eq!(game.car.rider, Some(Look::SOURCE_SELF));
        assert!(game.car.rider_seed.is_none());
        near(game.car.lean(), case["mounted"]["lean"].as_f64().unwrap());
        near(
            game.walker.perch,
            case["mounted"]["perch"].as_f64().unwrap(),
        );
        assert!(game.driving && player.controls(&game, Key::City(id)));
        let cause = match input["cause"].as_str().unwrap() {
            "exit" => ExitCause::Exit,
            "contact" => {
                game.last_impact = 13.;
                ExitCause::ContactThrow
            }
            name => {
                let fall = match name {
                    "slide" => Fall::Slide,
                    "kerb" => Fall::Kerb,
                    "over" => Fall::Over,
                    _ => panic!(),
                };
                let mut value = serde_json::to_value(&game.car).unwrap();
                value["two_state"]["fell"] = serde_json::to_value(fall).unwrap();
                game.car = serde_json::from_value(value).unwrap();
                ExitCause::ControllerFall(fall)
            }
        };
        let outcome = player
            .quick_exit(&mut game, &mut motion, &world, cause)
            .unwrap();
        assert_eq!(outcome.vehicle, id);
        assert!(!game.driving && player.city_id().is_none());
        let hurt_points = outcome.hurt_points;
        let shake = outcome.shake;
        outcome.after_hurt(&mut game);
        let expected = &case["walker"];
        for (name, actual) in [
            ("x", game.walker.x),
            ("y", game.walker.y),
            ("h", game.walker.h),
            ("vx", game.walker.vx),
            ("vy", game.walker.vy),
            ("down", game.walker.down),
            ("perch", game.walker.perch),
            ("gz", game.walker_support.height.unwrap()),
        ] {
            near(actual, expected[name].as_f64().unwrap());
        }
        assert_eq!(
            game.walker.animation.name.as_str(),
            expected["animation"].as_str().unwrap()
        );
        near(shake, case["shake"].as_f64().unwrap());
        near(
            hurt_points,
            case["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["hurt"].as_f64().unwrap())
                .sum(),
        );
        assert_eq!(ids.available(), 0);
        assert!(ids.is_live(id));
        assert_eq!(motion.loose().len(), 1);
        let c = &motion.loose()[0].vehicle().car;
        assert_eq!(motion.loose()[0].vehicle().id(), id);
        near(c.vx, case["car"]["vx"].as_f64().unwrap());
        near(c.vy, case["car"]["vy"].as_f64().unwrap());
        assert_eq!(
            c.two_wheel().unwrap().tipped,
            case["car"]["tipped"].as_i64().map(|v| v as i8)
        );
        assert!(c.rider.is_none() && c.courier.is_none() && c.two_wheel().unwrap().fell.is_none());
        assert_eq!(carried.carried(),Some(expected_colour),"Source player exit/fall keeps its bag carried; NPC ejection alone drops a bag");
        assert_eq!(game.car.x, 100.);
    }
}

#[test]
fn source_e_refuses_missing_exit_or_bag_priority_before_mutating_owners() {
    use native_player_vehicle::{ExitCause, MountAction};
    use sop_core::{
        crowd::Look,
        driving::{CourierColour, cycle::bags::Bag},
    };
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut support = Support::default();
    support.track(&Flat, 0., 0.);
    let vehicle = CityVehicle::from_restored_cycle(
        graph.budget(),
        &ids,
        Car::from_two_wheel(Kind::Moto, 0., 0., 0.).unwrap(),
        support,
        "#123456",
    )
    .unwrap();
    let id = vehicle.id();
    let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    motion.return_controlled(transfer).unwrap();
    // Let the actual source loose scheduler settle, then verify mounting does not
    // reset this field or create a solver on exit merely for presentation.
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    motion.finish_frame_without_contacts().unwrap();
    assert!(motion.loose()[0].settled());
    let traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut player = NativePlayerVehicle::default();
    let mut game = Game::default();
    game.car.x = 100.;
    game.walker.x = 0.;
    game.walker.y = 0.5;
    player.prepare_original(&mut game, &Flat).unwrap();
    let bag = Bag {
        id: 1,
        x: 0.,
        y: 0.6,
        heading: 0.,
        height: 0.,
        colour: CourierColour::Green.into(),
        age: 0.,
    };
    let before = serde_json::to_value(&game).unwrap();
    let mut carried = sop_core::driving::cycle::bags::Carried::default();
    assert_eq!(
        player
            .bag_action(&game, &motion, &traffic, &Flat, &[bag], &carried)
            .unwrap(),
        Some(native_player_vehicle::BagAction::Take(bag.id))
    );
    carried.carry(Some(sop_core::driving::cycle::bags::BagColour::Parcel));
    assert_eq!(
        player.bag_action(&game, &motion, &traffic, &Flat, &[bag], &carried),
        Ok(None)
    );
    let mut far = game.clone();
    far.walker.x = 7.;
    far.walker.y = 7.;
    assert_eq!(
        player
            .bag_action(&far, &motion, &traffic, &Flat, &[bag], &carried)
            .unwrap(),
        Some(native_player_vehicle::BagAction::PutDown)
    );
    assert_eq!(
        player.try_mount_loose(
            &mut game,
            &mut motion,
            &traffic,
            &Flat,
            &[bag],
            Look::SOURCE_SELF
        ),
        Err(Error::BagInteractionRequired)
    );
    assert_eq!(serde_json::to_value(&game).unwrap(), before);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert_eq!(
        player
            .try_mount_loose(
                &mut game,
                &mut motion,
                &traffic,
                &Flat,
                &[],
                Look::SOURCE_SELF
            )
            .unwrap(),
        MountAction::Mounted(id)
    );
    struct Missing;
    impl Ground for Missing {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("unavailable height sampled")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("unavailable cell sampled")
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let before = serde_json::to_value(&game).unwrap();
    assert_eq!(
        player
            .quick_exit(&mut game, &mut motion, &Missing, ExitCause::Exit)
            .unwrap_err(),
        Error::Unready
    );
    assert_eq!(serde_json::to_value(&game).unwrap(), before);
    assert!(player.controls(&game, Key::City(id)));
    assert_eq!(motion.reserved_returns(), 1);
    player
        .quick_exit(&mut game, &mut motion, &Flat, ExitCause::Exit)
        .unwrap();
    assert!(motion.loose()[0].settled());
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    assert!(!motion.loose()[0].active_this_step());
    motion.finish_frame_without_contacts().unwrap();
    assert!(ids.is_live(id));
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    game.walker.x = 0.;
    game.walker.y = 0.5;
    assert_eq!(
        player
            .try_mount_loose(
                &mut game,
                &mut motion,
                &traffic,
                &Flat,
                &[],
                Look::SOURCE_SELF
            )
            .unwrap(),
        MountAction::Mounted(id)
    );
    assert!(player.controls(&game, Key::City(id)));
    assert!(game.car.rider_seed.is_none());
}

#[test]
fn actual_recovery_death_knock_precedes_source_throw_knock_but_follows_ordinary_exit() {
    use native_player_vehicle::ExitCause;
    use sop_core::{clock::PragueTime, crowd::Look, random::SessionRandom};
    for cause in [ExitCause::Exit, ExitCause::ContactThrow] {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut support = Support::default();
        support.track(&Flat, 0., 0.);
        let vehicle = CityVehicle::from_restored_cycle(
            graph.budget(),
            &ids,
            Car::from_two_wheel(Kind::Moto, 0., 0., 0.).unwrap(),
            support,
            "#123456",
        )
        .unwrap();
        let id = vehicle.id();
        let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let transfer = motion.reserve_control_return(vehicle).unwrap();
        let mut game = Game::default();
        let mut player = NativePlayerVehicle::default();
        player
            .adopt_restored(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
            .unwrap();
        game.car.vx = 13.;
        game.last_impact = 13.;
        let outcome = player
            .quick_exit(&mut game, &mut motion, &Flat, cause)
            .unwrap();
        if cause == ExitCause::Exit {
            assert_eq!(game.walker.down, 2.2);
        } else {
            assert_eq!(game.walker.down, 0.);
        }
        let mut recovery = recovery::Recovery::default();
        let mut progress = sop_app::progress::Progress::new(
            PragueTime {
                day: 0,
                seconds: 0.,
            },
            1.,
        )
        .unwrap();
        progress.health.value = 5.;
        let mut random = SessionRandom::default();
        recovery
            .hurt(&mut game, &mut progress, &mut random, outcome.hurt_points)
            .unwrap();
        assert!(progress.health.dead());
        assert_eq!(game.walker.down, 99.);
        assert_eq!(random.draws(), 2);
        outcome.after_hurt(&mut game);
        assert_eq!(recovery.state.frozen, 3.2);
        assert_eq!(recovery.state.wasted_t, 3.);
        if cause == ExitCause::Exit {
            assert_eq!(game.walker.down, 99.);
        } else {
            assert_eq!(game.walker.down, 2.2);
            assert_eq!(game.walker.vx, 13. * 0.6);
            assert_eq!(game.walker.vy, 0.);
        }
        assert!(ids.is_live(id));
        assert_eq!(motion.loose()[0].vehicle().id(), id);
    }
}
