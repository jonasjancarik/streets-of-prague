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
    player.take_control(&mut game, vehicle).unwrap();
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
    let rejected = player.take_control(&mut game, other).unwrap_err();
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
        player.release_control(&mut game),
        Err(Error::NotControlled)
    ));
    assert_eq!(player.city_id(), Some(id));
    assert!(ids.is_live(id));
    game.driving = true;
    let returned = player.release_control(&mut game).unwrap();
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
        car.courier = Some(sop_core::driving::CourierColour::Green);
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
            Some(sop_core::driving::CourierColour::Green)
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
