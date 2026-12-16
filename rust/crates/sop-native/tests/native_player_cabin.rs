//! CPU owner admission, not renderer/save/native-device readiness.
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_motion::{HostBodies, Key, NativeMotion};
use native_player_vehicle::{ControlPhase, NativePlayerVehicle};
use sop_core::{
    city_identity::CityIds,
    crowd::Look,
    driving::Car,
    network::{GraphBudget, GraphLimits},
    play::{Game, Ground},
    support::Support,
    traffic::CityVehicle,
    vehicle::{self, BodyStyle, FourWheelClass},
};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        2.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn sedan() -> Car {
    let profile = vehicle::profiles()
        .find(|p| {
            p.class == FourWheelClass::Sedan
                && p.body_style == BodyStyle::Default
                && p.variant.as_ref().is_some_and(|v| v.id == "sedan")
        })
        .unwrap();
    Car::from_profile(profile, 0., 0., 0.).unwrap()
}
#[test]
fn cold_sedan_adoption_keeps_actual_body_identity_original_hatch_and_self_role() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let mut car = sedan();
    car.damage = 0.25;
    let variant = car.four_wheel().unwrap().variant.clone();
    let vehicle =
        CityVehicle::from_restored_four_wheel(&budget, &ids, car, Support::default(), "#123456")
            .unwrap();
    let id = vehicle.id();
    let mut game = Game::default();
    game.walker.perch = 1.2;
    let original = serde_json::to_value(&game.car).unwrap();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap();
    assert!(game.driving);
    assert_eq!(game.walker.perch, 0.);
    assert_eq!(player.phase(), Some(ControlPhase::Seated));
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(player.controlled_look(), Some(Look::SOURCE_SELF));
    assert_eq!(game.car.four_wheel().unwrap().variant, variant);
    assert_eq!(game.car.damage, 0.25);
    assert!(game.car.rider.is_none());
    assert_eq!(
        serde_json::to_value(&player.parked().unwrap().car).unwrap(),
        original
    );
    assert_eq!(motion.reserved_returns(), 1);
    assert!(ids.is_live(id));
    assert_eq!(ids.available(), 7);
    assert!(!player.contact_throw_required(&game));
    assert!(
        player
            .advance_presentation(&mut game, 0.01)
            .unwrap()
            .is_none()
    );
    let bodies = player.bodies(&mut game);
    assert!(bodies.controls(Key::City(id)));
    assert!(!bodies.controls(Key::Foreground));
    assert_eq!(bodies.keys().into_iter().flatten().count(), 2);
}
#[test]
fn cold_cabin_refusal_keeps_full_transfer_and_does_not_replace_original() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let vehicle = CityVehicle::from_restored_four_wheel(
        &budget,
        &ids,
        sedan(),
        Support::default(),
        "#123456",
    )
    .unwrap();
    let id = vehicle.id();
    let mut game = Game::default();
    let original = serde_json::to_value(&game.car).unwrap();
    let mut player = NativePlayerVehicle::default();
    let motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    let refused = player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap_err();
    assert_eq!(refused.error, native_player_vehicle::Error::Unready);
    assert_eq!(refused.transfer.vehicle().id(), id);
    assert!(ids.is_live(id));
    assert!(player.city_id().is_none());
    assert_eq!(serde_json::to_value(&game.car).unwrap(), original);
    assert!(!game.driving);
    drop(refused);
    assert_eq!(motion.reserved_returns(), 0);
    assert_eq!(ids.available(), 8);
}

fn owned_sedan() -> (NativePlayerVehicle, Game, NativeMotion, CityIds) {
    owned_cabin(sedan())
}
fn owned_cabin(car: Car) -> (NativePlayerVehicle, Game, NativeMotion, CityIds) {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 8).unwrap();
    let paint=if car.four_wheel().is_some_and(|c|c.class==FourWheelClass::Garbage){"#e8701e"}else{"#123456"};
    let vehicle =
        CityVehicle::from_restored_four_wheel(&budget, &ids, car, Support::default(), paint)
            .unwrap();
    let mut game = Game::default();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap();
    (player, game, motion, ids)
}
fn owner_tick(
    player: &mut NativePlayerVehicle,
    game: &mut Game,
    motion: &mut NativeMotion,
) -> native_player_vehicle::CabinProgress {
    player.prepare_boarding_step(game, motion).unwrap();
    game.tick_with_options(
        &Flat,
        Default::default(),
        1. / 60.,
        player.play_options(Default::default()),
    );
    player.reconcile_boarding(game, motion).unwrap()
}
#[test]
fn occupied_traffic_cancel_releases_one_actual_driver_and_remounts_same_lease() {
    occupied_driver(false);
}
#[test]
fn occupied_direct_entry_releases_driver_before_first_physical_step() {
    occupied_driver(true);
}
fn occupied_driver(direct: bool) {
    use sop_core::{traffic::{Traffic,SpawnSampler,SpawnKind,SpawnOutcome},crowd::Wardrobe};
    let f:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph=sop_core::network::DriveGraph::default();
    let _batch=graph.add_batch(serde_json::from_value(f["raws"].clone()).unwrap()).unwrap();
    let ids=CityIds::new(graph.budget(),8).unwrap();
    let mut traffic=Traffic::new(&graph,ids.clone(),Default::default()).unwrap();
    let sampler=SpawnSampler::new(&graph,vec![graph.edges()[0].clone()],SpawnKind::Explicit("sedan".into())).unwrap();
    let candidate=traffic.prepare_candidate(&graph,&sampler,&mut||0.5,&mut|_,_,_|true).unwrap().unwrap();
    assert!(matches!(traffic.admit_vehicle(&graph,candidate,&mut |_|true,&mut||0.5,Wardrobe::default()).unwrap(),SpawnOutcome::Spawned(_)));
    let vehicle=traffic.agents()[0].vehicle();let id=vehicle.id();
    let mut game=Game::default();game.car.x=vehicle.car.x+100.;game.car.y=vehicle.car.y;
    [game.walker.x,game.walker.y]=vehicle.car.interaction_vehicle().beside(vehicle.car.interaction_geometry.doors[0],0.55);
    game.walker_support.track(&Flat,game.walker.x,game.walker.y);
    let mut player=NativePlayerVehicle::default();player.prepare_original(&mut game,&Flat).unwrap();
    player.preflight_ordinary_entry(&game,vehicle,&Flat,Look::SOURCE_SELF).unwrap();
    let original=serde_json::to_value(&game.car).unwrap();let before=ids.available();
    let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    assert_eq!(player.interaction_choice(&game,&motion,traffic.agents(),&Flat,&[],&Default::default()).unwrap(),native_player_vehicle::InteractionChoice::Vehicle(Some(Key::City(id))));
    let reservation=motion.reserve_city_control_slot(id).unwrap();
    let (vehicle,driver)=traffic.detach_ordinary_driver(id).unwrap();
    let source=serde_json::to_value(&vehicle.car).unwrap();
    if direct {
        struct HemmedIn;
        impl Ground for HemmedIn {
            fn height(&self,_:f64,_:f64)->f64 {0.}
            fn solid(&self,_:f64,_:f64)->bool {true}
        }
        player.preflight_ordinary_entry(&game,&vehicle,&HemmedIn,Look::SOURCE_SELF).unwrap();
        player.enter_ordinary_traffic(&mut game,reservation.attach(vehicle),&motion,&HemmedIn,Look::SOURCE_SELF).unwrap();
        assert!(game.boarding.direct_driver());
        assert_eq!(player.city_id(),Some(id));
        assert_eq!(motion.reserved_returns(),1);
        player.ordinary_driver_released(driver).unwrap();
        assert!(game.seat_after_driver_release());
        assert_eq!(player.reconcile_boarding(&mut game,&mut motion).unwrap(),native_player_vehicle::CabinProgress::Seated(id));
        player.prepare_boarding_step(&game,&motion).unwrap();
        assert_eq!(ids.available(),before);
        assert!(game.driving && !game.boarding.active());
        return;
    }
    player.enter_ordinary_traffic(&mut game,reservation.attach(vehicle),&motion,&Flat,Look::SOURCE_SELF).unwrap();
    assert_eq!(player.city_id(),Some(id));assert!(!game.driving&&game.boarding.walking());
    assert!(traffic.agents().is_empty());assert_eq!(motion.reserved_returns(),1);
    let mut evictions=0;game.cancel_boarding_with_driver(|pulled|{assert!(!pulled);evictions+=1;false});
    assert_eq!(evictions,1);player.ordinary_driver_released(driver).unwrap();
    player.reconcile_boarding(&mut game,&mut motion).unwrap();
    assert!(player.city_id().is_none());assert_eq!(motion.reserved_returns(),0);
    assert_eq!(motion.loose()[0].vehicle().id(),id);assert!(motion.loose()[0].vehicle().has_empty_cabin());
    assert_eq!(serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap(),source);
    assert_eq!(serde_json::to_value(&game.car).unwrap(),original);assert_eq!(ids.available(),before);
    player.interact_selected_cabin(&mut game,&mut motion,&Flat,Some(Key::City(id)),Look::SOURCE_SELF,&mut |_|true).unwrap();
    for _ in 0..420{if owner_tick(&mut player,&mut game,&mut motion)==native_player_vehicle::CabinProgress::Seated(id){break}}
    assert!(game.driving);assert_eq!(player.city_id(),Some(id));assert_eq!(ids.available(),before);
    assert_eq!(evictions,1,"vacant remount has no second actual driver callback");
}
#[test]
fn actual_shared_timed_exit_remount_and_cancel_preserve_one_body_and_return_slot() {
    timed_exit_remount_cancel(sedan());
}
#[test]
fn actual_hatch_profiles_use_same_timed_exit_cancel_remount_and_physical_controller(){
    for name in [None,Some("Schade|Vima|1.2"),Some("Dalmaji|Kuro|1.6 D")] {timed_exit_remount_cancel(Car::from_profile(vehicle::profile(FourWheelClass::Hatch,name).unwrap(),0.,0.,0.).unwrap());}
}
#[test]
fn actual_base_van_uses_same_timed_exit_cancel_remount_and_physical_controller() {
    timed_exit_remount_cancel(
        Car::from_profile(
            vehicle::profile(FourWheelClass::Van, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap(),
    );
}
#[test]
fn actual_named_suv_uses_same_timed_exit_cancel_remount_and_physical_controller() {
    timed_exit_remount_cancel(
        Car::from_profile(
            vehicle::profile(FourWheelClass::Suv, Some("Schade|Vexa|1.5 T")).unwrap(),
            1.,
            -179.,
            0.7,
        )
        .unwrap(),
    );
}
#[test]
fn actual_named_estate_uses_same_timed_exit_cancel_remount_and_physical_controller() {
    timed_exit_remount_cancel(
        Car::from_profile(
            vehicle::profile(FourWheelClass::Estate, Some("Schade|Avanta Kombi|1.4 T")).unwrap(),
            1.,
            -179.,
            0.7,
        )
        .unwrap(),
    );
}
#[test]
fn actual_named_coupe_uses_same_timed_exit_cancel_remount_and_physical_controller() {
    timed_exit_remount_cancel(
        Car::from_profile(
            vehicle::profile(FourWheelClass::Coupe, Some("Kronberg|Silhouette|3.0 S")).unwrap(),
            1.,
            -179.,
            0.7,
        )
        .unwrap(),
    );
}
#[test]
fn actual_named_pickup_uses_same_timed_exit_cancel_remount_and_physical_controller() {
    timed_exit_remount_cancel(
        Car::from_profile(
            vehicle::profile(FourWheelClass::Pickup, Some("Prairie|Rancher|5.0 V8")).unwrap(),
            1.,
            -179.,
            0.7,
        )
        .unwrap(),
    );
}
fn timed_exit_remount_cancel(car: Car) {
    use native_player_vehicle::{CabinAction, CabinProgress};
    let expected_class = car.four_wheel().unwrap().class;
    let (mut player, mut game, mut motion, ids) = owned_cabin(car);
    let id = player.city_id().unwrap();
    let original = serde_json::to_value(&player.parked().unwrap().car).unwrap();
    assert!(
        matches!(player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap(),CabinAction::Progress(CabinProgress::Exiting(x)) if x==id)
    );
    assert_eq!(player.phase(), Some(ControlPhase::Exiting));
    assert!(game.driving);
    let paused = game.boarding.play;
    game.paused = true;
    assert_eq!(
        owner_tick(&mut player, &mut game, &mut motion),
        CabinProgress::None
    );
    assert_eq!(
        serde_json::to_value(game.boarding.play).unwrap(),
        serde_json::to_value(paused).unwrap()
    );
    game.paused = false;
    for _ in 0..180 {
        if matches!(owner_tick(&mut player,&mut game,&mut motion),CabinProgress::Returned{id:x,cancelled:false} if x==id)
        {
            break;
        }
    }
    assert!(!game.driving);
    assert!(player.city_id().is_none());
    assert_eq!(motion.loose().len(), 1);
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert!(motion.loose()[0].vehicle().has_empty_cabin());
    assert!(motion.loose()[0].vehicle().car.physical.is_none());
    assert_eq!(serde_json::to_value(&game.car).unwrap(), original);
    assert_eq!(motion.reserved_returns(), 0);
    assert!(ids.is_live(id));
    let graph = sop_core::network::DriveGraph::default();
    let traffic =
        native_traffic::NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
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
    assert!(matches!(action,CabinAction::Progress(CabinProgress::Entering(x)) if x==id));
    assert_eq!(player.phase(), Some(ControlPhase::Entering));
    assert!(!game.driving);
    assert_eq!(motion.reserved_returns(), 1);
    assert!(motion.loose().is_empty());
    assert!(!player.bodies(&mut game).controls(Key::City(id)));
    assert!(
        matches!(player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap(),CabinAction::Progress(CabinProgress::Returned{id:x,cancelled:true}) if x==id)
    );
    assert_eq!(motion.loose()[0].vehicle().id(), id);
    assert_eq!(motion.reserved_returns(), 0);
    player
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
    for _ in 0..240 {
        if owner_tick(&mut player, &mut game, &mut motion) == CabinProgress::Seated(id) {
            break;
        }
    }
    assert!(game.driving);
    assert_eq!(player.phase(), Some(ControlPhase::Seated));
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(ids.available(), 7);
    assert_eq!(motion.reserved_returns(), 1);
    assert!(motion.loose().is_empty());
    assert_eq!(
        serde_json::to_value(&player.parked().unwrap().car).unwrap(),
        original
    );
    assert_eq!(game.car.four_wheel().unwrap().class, expected_class);
    let x = game.car.x;
    for _ in 0..30 {
        player.prepare_boarding_step(&game, &motion).unwrap();
        game.tick_with_options(
            &Flat,
            sop_core::driving::Controls {
                throttle: 0.5,
                ..Default::default()
            },
            1. / 60.,
            player.play_options(Default::default()),
        );
        player.reconcile_boarding(&mut game, &mut motion).unwrap();
    }
    assert!(game.car.physical.is_some());
    assert!(game.car.x > x + 0.001);
    assert_eq!(player.controlled_key(), Key::City(id));
    assert_eq!(ids.available(), 7);
    assert_eq!(motion.reserved_returns(), 1);
}
#[test]
fn cancelled_middle_entry_restores_real_loose_order_without_a_new_lease() {
    use native_player_vehicle::{CabinAction, CabinProgress};
    let graph = sop_core::network::DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut order = Vec::new();
    for x in [50., 0., 100.] {
        let mut car = sedan();
        car.x = x;
        let v = CityVehicle::from_restored_four_wheel(
            graph.budget(),
            &ids,
            car,
            Support::default(),
            "#123456",
        )
        .unwrap();
        order.push(v.id());
        let transfer = motion.reserve_control_return(v).unwrap();
        motion.return_controlled(transfer).unwrap();
    }
    let mut game = Game::default();
    let door = motion.loose()[1].vehicle().car.interaction_geometry.doors[0];
    [game.walker.x, game.walker.y] = motion.loose()[1]
        .vehicle()
        .car
        .interaction_vehicle()
        .beside(door, 0.55);
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let traffic =
        native_traffic::NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    assert!(
        matches!(player.try_interact_loose_with_cabins(&mut game,&mut motion,&traffic,&Flat,&[],Look::SOURCE_SELF,&mut|_|true).unwrap(),CabinAction::Progress(CabinProgress::Entering(id)) if id==order[1])
    );
    assert_eq!(
        player
            .bodies(&mut game)
            .borrowed_loose_index(Key::City(order[1])),
        Some(1)
    );
    player
        .interact_owned_cabin(&mut game, &mut motion, &Flat)
        .unwrap();
    assert_eq!(
        motion
            .loose()
            .iter()
            .map(|v| v.vehicle().id())
            .collect::<Vec<_>>(),
        order
    );
    assert_eq!(ids.available(), 5);
    assert!(!game.driving);
    assert!(player.city_id().is_none());
    assert_eq!(motion.reserved_returns(), 0);
    assert_eq!(
        player.reconcile_boarding(&mut game, &mut motion).unwrap(),
        CabinProgress::None
    );
}

#[test]
fn entering_hosted_body_keeps_actual_active_pass_order() {
    use std::cell::RefCell;
    struct NoOtherActors(RefCell<Vec<[f64; 2]>>);
    impl native_motion::TrafficAccess for NoOtherActors {
        fn candidates(
            &self,
            p: [f64; 2],
            _: f64,
            _: &mut native_motion::Candidates,
        ) -> Result<(), native_motion::Error> {
            self.0.borrow_mut().push(p);
            Ok(())
        }
        fn vehicle(&self, _: sop_core::city_identity::CityActorId) -> Option<&CityVehicle> {
            None
        }
        fn vehicle_mut(
            &mut self,
            _: sop_core::city_identity::CityActorId,
        ) -> Option<&mut CityVehicle> {
            None
        }
        fn take_for_shunt(
            &mut self,
            _: sop_core::city_identity::CityActorId,
        ) -> Option<CityVehicle> {
            None
        }
    }
    let graph = sop_core::network::DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut order = Vec::new();
    for x in [50., 0., 100.] {
        let mut car = sedan();
        car.x = x;
        let v = CityVehicle::from_restored_four_wheel(
            graph.budget(),
            &ids,
            car,
            Support::default(),
            "#123456",
        )
        .unwrap();
        order.push(v.id());
        let t = motion.reserve_control_return(v).unwrap();
        motion.return_controlled(t).unwrap();
    }
    let mut game = Game::default();
    let c = &motion.loose()[1].vehicle().car;
    [game.walker.x, game.walker.y] = c
        .interaction_vehicle()
        .beside(c.interaction_geometry.doors[0], 0.55);
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let traffic =
        native_traffic::NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    player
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
    owner_tick(&mut player, &mut game, &mut motion);
    player.advance_parked(&mut game, &Flat, 1. / 60.).unwrap();
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    let mut other = NoOtherActors(RefCell::new(Vec::new()));
    motion
        .collide_owned_without_cycles(&mut player.bodies(&mut game), &mut other, &Flat)
        .unwrap();
    let actual = other.0.borrow();
    assert_eq!(actual.len(), 4);
    assert_eq!([actual[1][0], actual[2][0], actual[3][0]], [50., 0., 100.]);
    assert_eq!(player.city_id(), Some(order[1]));
    assert!(!game.driving);
}

#[test]
fn real_final_boarding_tick_is_not_coasted_twice_after_same_frame_return() {
    use native_player_vehicle::CabinProgress;
    let (mut player, mut game, mut motion, _ids) = owned_sedan();
    let id = player.city_id().unwrap();
    player
        .interact_owned_cabin(&mut game, &mut motion, &Flat)
        .unwrap();
    let mut returned = false;
    for _ in 0..180 {
        // A genuine body can receive velocity while its door sequence runs.
        // Keep this CPU input nonzero so a second coast step is observable.
        game.car.vx = 1.;
        if matches!(owner_tick(&mut player,&mut game,&mut motion),CabinProgress::Returned{id:x,cancelled:false} if x==id)
        {
            returned = true;
            break;
        }
    }
    assert!(returned);
    let before = serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap();
    assert!(motion.loose()[0].vehicle().car.vx > 0.);
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    assert_eq!(
        serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap(),
        before,
        "same frame advanced already-updated body twice"
    );
    motion.finish_frame_without_contacts().unwrap();
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    assert_ne!(
        serde_json::to_value(&motion.loose()[0].vehicle().car).unwrap(),
        before,
        "next real loose step must resume coast"
    );
}

#[test]
fn actual_left_joins_loose_during_rise_before_later_same_lease_shunts() {
    use native_motion::{Candidates, Error, StandingCircles, StandingTrafficAccess, TrafficAccess};
    use sop_core::{
        city_identity::CityActorId,
        network::DriveGraph,
        traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic, TrafficLimits},
    };
    struct Cars(Traffic);
    impl TrafficAccess for Cars {
        fn candidates(&self, p: [f64; 2], r: f64, out: &mut Candidates) -> Result<(), Error> {
            for a in self.0.agents() {
                let v = a.vehicle();
                if (v.car.x - p[0]).hypot(v.car.y - p[1]) < r {
                    out.push(Key::City(v.id()))?;
                }
            }
            Ok(())
        }
        fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
            self.0
                .agents()
                .iter()
                .map(|a| a.vehicle())
                .find(|v| v.id() == id)
        }
        fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
            self.0.vehicle_mut(id)
        }
        fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle> {
            self.0.detach(id)
        }
    }
    impl StandingTrafficAccess for Cars {
        fn traffic_actors(&self, out: &mut Candidates) -> Result<(), Error> {
            for a in self.0.agents() {
                out.push(Key::City(a.vehicle().id()))?;
            }
            Ok(())
        }
        fn resting_circles(
            &self,
            _: [f64; 2],
            _: f64,
            _: &mut StandingCircles,
        ) -> Result<(), Error> {
            assert!(self.0.agents().is_empty());
            Ok(())
        }
    }
    let mut graph = DriveGraph::default();
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let _batch = graph
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 8).unwrap();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut before = Vec::new();
    for x in [50., 100.] {
        let mut c = sedan();
        c.x = x;
        let mut v = CityVehicle::from_restored_four_wheel(
            graph.budget(),
            &ids,
            c,
            Support::default(),
            "#123456",
        )
        .unwrap();
        v.car.vx = 8.;
        v.support.track(&Flat, x, 0.);
        before.push(v.id());
        let t = motion.reserve_control_return(v).unwrap();
        motion.return_controlled(t).unwrap();
    }
    let v = CityVehicle::from_restored_four_wheel(
        graph.budget(),
        &ids,
        sedan(),
        Support::default(),
        "#123456",
    )
    .unwrap();
    let target = v.id();
    let mut game = Game::default();
    game.car.x = -100.;
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let transfer = motion.reserve_control_return(v).unwrap();
    player
        .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
        .unwrap();
    player
        .interact_owned_cabin(&mut game, &mut motion, &Flat)
        .unwrap();
    assert!(game.driving);
    assert_eq!(
        player
            .bodies(&mut game)
            .borrowed_loose_index(Key::City(target)),
        None
    );
    for _ in 0..30 {
        owner_tick(&mut player, &mut game, &mut motion);
        if !game.driving {
            break;
        }
    }
    assert!(!game.driving && game.boarding.active());
    assert_eq!(player.phase(), Some(ControlPhase::Exiting));
    assert_eq!(
        player
            .bodies(&mut game)
            .borrowed_loose_index(Key::City(target)),
        Some(2)
    );
    assert!(!player.bodies(&mut game).controls(Key::City(target)));
    let play = serde_json::to_value(game.boarding.play).unwrap();
    game.paused = true;
    owner_tick(&mut player, &mut game, &mut motion);
    assert_eq!(serde_json::to_value(game.boarding.play).unwrap(), play);
    game.paused = false;
    // Real source Traffic-owned hatch leases append after LEFT during Rise.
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
    let mut after = Vec::new();
    for x in [53.3, 103.3] {
        let SpawnOutcome::Spawned(id) = traffic
            .spawn(
                &graph,
                &sampler,
                &mut || if x < 100. { 0.25 } else { 0.75 },
                &mut |_, _, _| true,
                &mut |_| true,
            )
            .unwrap()
        else {
            panic!("actual source hatch spawn refused")
        };
        let v = traffic.vehicle_mut(id).unwrap();
        v.car.x = x;
        v.car.y = 0.;
        v.car.h = 0.;
        v.car.vx = 0.;
        v.car.vy = 0.;
        v.support.track(&Flat, x, 0.);
        after.push(id);
    }
    let mut cars = Cars(traffic);
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    motion
        .collide_owned_without_cycles(&mut player.bodies(&mut game), &mut cars, &Flat)
        .unwrap();
    motion
        .collide_standing_owned_without_cycles(&mut player.bodies(&mut game), &mut cars, &Flat)
        .unwrap();
    assert!(cars.0.agents().is_empty());
    assert_eq!(
        motion
            .events()
            .iter()
            .filter(|e| e.detached.is_some())
            .count(),
        2
    );
    assert_eq!(
        player
            .bodies(&mut game)
            .borrowed_loose_index(Key::City(target)),
        Some(2)
    );
    for _ in 0..180 {
        if matches!(owner_tick(&mut player,&mut game,&mut motion),native_player_vehicle::CabinProgress::Returned{id,cancelled:false} if id==target)
        {
            break;
        }
    }
    assert!(!game.boarding.active());
    assert!(player.city_id().is_none());
    let expected = [before[0], before[1], target, after[0], after[1]];
    assert_eq!(
        motion
            .loose()
            .iter()
            .map(|v| v.vehicle().id())
            .collect::<Vec<_>>(),
        expected
    );
    for id in expected {
        assert!(ids.is_live(id));
    }
}

#[test]
fn external_van_left_rise_loose_and_remount_keep_actual_lease_and_readback(){external_cabin_return(FourWheelClass::Van);}
#[test]
fn actual_heavy_cabins_keep_external_authority_exit_cancel_remount_and_lease(){
    for class in [FourWheelClass::Truck,FourWheelClass::Artic,FourWheelClass::Garbage]{external_cabin_return(class);}
}
fn external_cabin_return(class:FourWheelClass){
    use native_player_vehicle::{CabinAction,CabinProgress};
    let (mut player,mut game,mut motion,ids)=owned_cabin(Car::from_profile(vehicle::profile(class,None).unwrap(),0.,0.,0.).unwrap());
    let id=player.city_id().unwrap();
    let readback=sop_core::driving::ExternalMotion {wheel_count:4,owner:2,sequence:1,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[1.,2.,3.,4.],wheel_steering:[0.1,0.2,0.,0.],wheel_contact:[true;4],suspension_length:[0.11,0.12,0.13,0.14],up:1.,sleeping:false};
    game.car.external_motion=Some(readback);game.car.origin[2]=2.;
    // Receiver-only frozen external readback. The real-world dual-body case
    // separately proves the sole Scene step and rejects duplicate proxy input.
    fn external_tick(player:&mut NativePlayerVehicle,game:&mut Game,motion:&mut NativeMotion)->CabinProgress{
        player.prepare_boarding_step(game,motion).unwrap();
        game.tick_with_car_step(&Flat,Default::default(),1./60.,player.play_options(Default::default()),|_,_,_,_|Ok::<_,()>(sop_core::play::native_car::Step::default())).unwrap();
        player.reconcile_boarding(game,motion).unwrap()
    }
    assert!(matches!(player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap(),CabinAction::Progress(CabinProgress::Exiting(x))if x==id));
    let mut left=false;
    for _ in 0..180{if matches!(external_tick(&mut player,&mut game,&mut motion),CabinProgress::Returned{id:x,cancelled:false}if x==id){left=true;break;}}
    assert!(left&&!game.driving&&player.city_id().is_none());
    assert_eq!(motion.vehicle(id).unwrap().car.external_motion,Some(readback));
    assert!(motion.vehicle(id).unwrap().car.physical.is_none());assert!(ids.is_live(id));
    motion.queue_external_contacts(2,1,&[None;32]).unwrap();
    let before=serde_json::to_value(&motion.vehicle(id).unwrap().car).unwrap();
    motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();motion.finish_frame_without_contacts().unwrap();
    assert_eq!(serde_json::to_value(&motion.vehicle(id).unwrap().car).unwrap(),before,"legacy loose coast changed the external body");
    let graph=sop_core::network::DriveGraph::default();let traffic=native_traffic::NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();
    assert!(matches!(player.try_interact_loose_with_cabins(&mut game,&mut motion,&traffic,&Flat,&[],Look::SOURCE_SELF,&mut|_|true).unwrap(),CabinAction::Progress(CabinProgress::Entering(x))if x==id));
    assert!(matches!(player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap(),CabinAction::Progress(CabinProgress::Returned{id:x,cancelled:true})if x==id));
    assert_eq!(motion.vehicle(id).unwrap().car.external_motion,Some(readback));assert!(ids.is_live(id));
    assert!(matches!(player.try_interact_loose_with_cabins(&mut game,&mut motion,&traffic,&Flat,&[],Look::SOURCE_SELF,&mut|_|true).unwrap(),CabinAction::Progress(CabinProgress::Entering(x))if x==id));
    for _ in 0..240{if external_tick(&mut player,&mut game,&mut motion)==CabinProgress::Seated(id){break;}}
    assert!(game.driving);assert_eq!(player.city_id(),Some(id));assert_eq!(game.car.external_motion,Some(readback));
    assert!(game.car.physical.is_none()&&motion.loose().is_empty()&&ids.is_live(id));assert_eq!(motion.reserved_returns(),1);
}

#[test]
fn one_e_choice_keeps_source_service_order_bag_priority_and_live_ids() {
    use native_player_vehicle::{BagAction, InteractionChoice};
    use sop_core::driving::{CourierColour,cycle::bags::Bag};
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 4).unwrap();
    let service = |class| {
        let profile = vehicle::profile(class,None).unwrap();
        let car = Car::from_profile(profile,0.,0.,0.).unwrap();
        let paint=if class==FourWheelClass::Fire{CityVehicle::SOURCE_FIRE_PAINT}else{CityVehicle::SOURCE_AMBULANCE_PAINT};
        CityVehicle::from_restored_four_wheel(&budget,&ids,car,Support::default(),paint).unwrap()
    };
    let mut engine = service(FourWheelClass::Fire);
    let ambulance = service(FourWheelClass::Ambulance);
    let mut game = Game::default();
    game.car.x = 100.;
    game.walker.x = 0.;
    game.walker.y = 3.;
    game.walker_support.track(&Flat,0.,3.);
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game,&Flat).unwrap();
    let motion = NativeMotion::with_graph(Default::default(),&budget).unwrap();
    let agents:&[sop_core::traffic::Agent]=&[];
    let bag=Bag { id:71, x:0., y:3., heading:0.,height:2.,colour:CourierColour::Green.into(), age:0. };
    let before=serde_json::to_value(&game).unwrap();
    let choose = |a:&CityVehicle,b:&CityVehicle,bags:&[Bag]| {
        player.interaction_choice_with_external(&game,&motion,agents,&Flat,bags,
            &Default::default(),[a,b].into_iter()).unwrap()
    };
    let seat=|v:&CityVehicle|InteractionChoice::Vehicle(Some(Key::City(v.id())));
    assert_eq!(choose(&engine,&ambulance,&[]),seat(&engine));
    assert_eq!(choose(&ambulance,&engine,&[]),seat(&ambulance));
    assert_eq!(choose(&engine,&ambulance,&[bag]),InteractionChoice::Bag(BagAction::Take(bag.id)));
    engine.car.burnt=Some(true);
    assert_eq!(choose(&engine,&ambulance,&[]),seat(&ambulance));
    assert_eq!(serde_json::to_value(&game).unwrap(),before);
    assert!(ids.is_live(engine.id()) && ids.is_live(ambulance.id()));
    assert_eq!(ids.available(),2);
}

#[test]
fn original_hatch_exit_keeps_the_same_body_and_source_jump_threshold() {
    for speed in [2.5, 2.51, 3.99, 4., 15.] {
        let mut game=Game::default();
        game.car=Car::new(0.,0.,0.);
        game.car.vx=speed;
        let graph=GraphBudget::new(GraphLimits::default());
        let ids=CityIds::new(&graph,8).unwrap();
        game.car.append_source_loose(&ids).unwrap();
        game.take_seat();
        let mut player=NativePlayerVehicle::default();
        let effect=player.original_immediate_exit(&mut game,&Flat).unwrap();
        if speed<=2.5 {
            assert!(effect.is_none() && game.driving);
            continue;
        }
        let effect=effect.unwrap();
        assert!(!game.driving && game.car.source_loose().is_member());
        assert_eq!(game.car.vx,speed);
        assert_eq!(effect.hurt_points,if speed>=4. {speed*1.2} else {0.});
        assert_eq!(game.walker.down>0.,speed>=4.);
        assert_eq!(game.walker_support.height,Some(2.));
        assert!(player.original_immediate_exit(&mut game,&Flat).unwrap().is_none());
    }
}
