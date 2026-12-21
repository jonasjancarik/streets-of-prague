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
#[allow(dead_code)]
#[path = "../src/native_tram_candidate.rs"]
mod native_tram_candidate;
#[allow(dead_code)]
#[path = "../src/native_tram_service.rs"]
mod native_tram_service;
#[allow(dead_code)]
#[path = "../src/native_tram_picture.rs"]
mod native_tram_picture;
// Match production's one shared CPU Scene without embedding its unrelated
// private unit-test inventory in this focused Source consumer carrier.
#[cfg(feature = "rapier-physics")]
use sop_physics as native_physics;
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
struct Survey(std::cell::Cell<usize>);
impl Ground for Survey {
    fn height(&self, _: f64, _: f64) -> f64 {
        self.0.set(self.0.get() + 1);
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool { false }
}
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
fn actual_arrest_pre_snapshot_returns_bike_entering_and_out_rise_once_without_next_coast_skip(){
    use native_player_vehicle::{NativePlayerVehicle,ScriptReturn,CabinAction,CabinProgress};
    use sop_core::{crowd::Look,support::Support,traffic::CityVehicle,two_wheel::Kind,vehicle::{self,FourWheelClass}};
    for mode in ["bike","entering","out_rise"]{
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),32).unwrap();
        let mut game=Game::default();let mut player=NativePlayerVehicle::default();
        player.prepare_original(&mut game,&Flat).unwrap();
        let hatch=serde_json::to_value(&game.car).unwrap();
        let mut support=Support::default();support.track(&Flat,20.,0.);
        let car=if mode=="bike"{Car::from_two_wheel(Kind::Bike,20.,0.,0.).unwrap()}else{Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),20.,0.,0.).unwrap()};
        let vehicle=if mode=="bike"{CityVehicle::from_restored_cycle(graph.budget(),&ids,car,support,"#aabbcc").unwrap()}else{CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,support,"#aabbcc").unwrap()};
        let id=vehicle.id();let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();let bridge=NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let transfer=motion.reserve_control_return(vehicle).unwrap();
        if mode=="bike"{player.adopt_restored(&mut game,transfer,&motion,&Flat,Look::SOURCE_SELF).unwrap();}else{player.adopt_restored_four_wheel(&mut game,transfer,&motion,&Flat,Look::SOURCE_SELF).unwrap();}
        if mode=="entering"{
            player.leave_for_script(&mut game,&mut motion,&Flat,None).unwrap();
            let v=motion.vehicle(id).unwrap();let door=v.car.interaction_geometry.doors[0];[game.walker.x,game.walker.y]=v.car.interaction_vehicle().beside(door,0.55);game.walker_support.track(&Flat,game.walker.x,game.walker.y);
            let traffic=NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();
            assert!(matches!(player.try_interact_loose_with_cabins(&mut game,&mut motion,&traffic,&Flat,&[],Look::SOURCE_SELF,&mut |_|true).unwrap(),CabinAction::Progress(CabinProgress::Entering(x)) if x==id));
        }else if mode=="out_rise"{player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap();}
        for _ in 0..180{
            player.prepare_boarding_step(&game,&motion).unwrap();
            game.tick_with_options(&Flat,Controls{handbrake:true,..Default::default()},1./60.,player.play_options(Default::default()));
            player.advance_parked(&mut game,&Flat,1./60.).unwrap();player.reconcile_boarding(&mut game,&mut motion).unwrap();
            motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
            if mode!="out_rise"||!game.driving&&game.boarding.active(){break}
            motion.finish_frame_without_contacts().unwrap();
        }
        if mode=="out_rise"{assert!(!game.driving&&game.boarding.active());}
        let before=serde_json::to_value(&game).unwrap();
        if mode!="bike"{assert!(player.cancel_for_script(&mut game,&mut motion).is_err());assert_eq!(serde_json::to_value(&game).unwrap(),before);}
        let wrong=bridge.pre_snapshot_return(&motion,7,41,id).unwrap();let mut wrong=ScriptReturn::new(wrong,8,41);
        {let mut bodies=player.bodies(&mut game);let result=if mode=="bike"{bodies.arrest_leave(&mut motion,&Flat,None,Some(&mut wrong)).map(|_|())}else{bodies.arrest_cancel(&mut motion,Some(&mut wrong))};assert!(result.is_err());}
        assert_eq!(serde_json::to_value(&game).unwrap(),before);assert!(motion.vehicle(id).is_none());assert!(ids.is_live(id));
        let permit=bridge.pre_snapshot_return(&motion,7,41,id).unwrap();let mut step=ScriptReturn::new(permit,7,41);
        {let mut bodies=player.bodies(&mut game);bodies.arrest_cancel(&mut motion,Some(&mut step)).unwrap();if mode=="bike"{bodies.arrest_leave(&mut motion,&Flat,None,Some(&mut step)).unwrap();}}
        assert!(!game.driving&&!game.boarding.active());assert_eq!(player.city_id(),None);assert_eq!(serde_json::to_value(&game.car).unwrap(),hatch);
        assert_eq!(motion.loose().iter().filter(|v|v.vehicle().id()==id).count(),1);assert!(motion.loose().iter().find(|v|v.vehicle().id()==id).unwrap().active_this_step());
        assert!(bridge.pre_snapshot_return(&motion,7,41,id).is_err(),"same permit cannot authorize a second return");
        let mut expected=motion.vehicle(id).unwrap().car.clone();let mut support=motion.vehicle(id).unwrap().support.clone();
        motion.finish_frame_without_contacts().unwrap();
        sop_core::play::native_car::advance(&mut expected,&mut support,&Flat,None,1./60.).unwrap();
        motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
        assert_eq!(serde_json::to_value(&motion.vehicle(id).unwrap().car).unwrap(),serde_json::to_value(&expected).unwrap(),"the current-step receipt must not skip next step's genuine coast");
    }
}
#[test]
fn actual_police_owner_enters_shared_snapshot_and_pair_without_loose_or_lease_duplication() {
    use native_motion::{Body,HostBodies,Key};
    use sop_core::{network::NetworkError,presentation::{self,Transform},support::Support,traffic::{CityVehicle,SpawnKind,SpawnOutcome,SpawnSampler,Traffic}};
    struct Owned<'a>{game:&'a mut Game,vehicle:CityVehicle,pose:Transform}
    impl HostBodies for Owned<'_>{
        fn game(&self)->&Game{self.game} fn game_mut(&mut self)->&mut Game{self.game}
        fn controlled_key(&self)->Key{Key::Foreground}
        fn active_keys(&self)->[Option<Key>;2]{[self.game.driving.then_some(Key::Foreground),None]}
        fn external_count(&self)->usize{1}
        fn external_key(&self,i:usize)->Option<Key>{(i==0).then_some(Key::City(self.vehicle.id()))}
        fn external_active(&self,key:Key)->bool{key==Key::City(self.vehicle.id())}
        fn external_emergency(&self,key:Key)->bool{key==Key::City(self.vehicle.id())}
        fn body(&self,key:Key)->Option<Body<'_>>{let(car,support,transform)=match key{Key::Foreground=>(&self.game.car,&self.game.car_support,None),Key::City(id) if id==self.vehicle.id()=>(&self.vehicle.car,&self.vehicle.support,Some(self.pose)),_=>return None};Some(Body{car,support,held:false,transform})}
        fn car_mut(&mut self,key:Key)->Option<&mut Car>{match key{Key::Foreground=>Some(&mut self.game.car),Key::City(id) if id==self.vehicle.id()=>Some(&mut self.vehicle.car),_=>None}}
        fn pair_mut(&mut self,a:Key,b:Key)->Option<(&mut Car,&mut Car)>{match(a,b){(Key::Foreground,Key::City(id)) if id==self.vehicle.id()=>Some((&mut self.game.car,&mut self.vehicle.car)),(Key::City(id),Key::Foreground) if id==self.vehicle.id()=>Some((&mut self.vehicle.car,&mut self.game.car)),_=>None}}
        fn refresh_transform(&mut self,key:Key,ground:&impl Ground)->Result<(),native_motion::Error>{let b=self.body(key).ok_or(native_motion::Error::Provider)?;let pose=presentation::car_transform(b.car,b.support,ground).map_err(|_|native_motion::Error::Unready)?;if key==Key::City(self.vehicle.id()){self.pose=pose;}Ok(())}
        fn record_impact(&mut self,_:Key,_:Key,_:f64){}
    }
    let raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph=DriveGraph::default();let _batch=graph.add_batch(serde_json::from_value(raw["raws"].clone()).unwrap()).unwrap();let ids=CityIds::new(graph.budget(),1024).unwrap();
    let mut source=Traffic::new(&graph,ids.clone(),Default::default()).unwrap();let sampler=SpawnSampler::new(&graph,vec![graph.edges()[0].clone()],SpawnKind::Explicit("police".into())).unwrap();
    let candidate=source.prepare_candidate(&graph,&sampler,&mut ||0.5,&mut |_,_,_|true).unwrap().unwrap();
    let SpawnOutcome::Spawned(id)=source.admit_police(&graph,candidate,&mut ||true,&mut ||0.5).unwrap()else{panic!("actual source police")};
    let mut vehicle=source.detach(id).unwrap();assert!(!vehicle.has_empty_cabin());
    vehicle.support=Support::default();vehicle.support.track(&Flat,vehicle.car.x,vehicle.car.y);
    let (x,y,h)=(vehicle.car.x,vehicle.car.y,vehicle.car.h);let mut game=Game::default();game.car=Car::new(x-2.*h.cos(),y-2.*h.sin(),h);game.car.vx=5.*h.cos();game.car.vy=5.*h.sin();game.driving=true;game.refresh_support(&Flat);
    let pose=presentation::car_transform(&vehicle.car,&vehicle.support,&Flat).unwrap();let mut host=Owned{game:&mut game,vehicle,pose};
    let mut traffic=NativeTraffic::new(&graph,ids.clone(),Default::default()).unwrap();let mut offscreen=|_,_|false;let mut f=input(host.game(),&[],&mut offscreen,false);f.density.graphics=0.;traffic.initialize(&graph,&Flat,&mut f,&mut ||0.5,&mut |_|true).unwrap();
    let mut bridge=NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();let mut motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
    let mut f=input(host.game(),&[],&mut offscreen,false);f.density.graphics=0.;bridge.step_traffic_owned_with_people(&graph,&Flat,&mut traffic,&motion,&host,&mut f,&[],&mut ||0.5,&mut |_|true).unwrap();
    assert_eq!(traffic.status()["emergency_snapshot"],1);
    let mut found=vec![];traffic.frozen_cars_near([x,y],8.,&mut |key|{found.push(key);Ok::<_,NetworkError>(())}).unwrap();assert!(found.contains(&BodyKey::City(id)));
    bridge.collide_owned_without_cycles(&mut motion,&mut traffic,&mut host,&Flat).unwrap();assert_eq!(motion.events().len(),1);assert!(motion.events()[0].detached.is_none());
    assert!(motion.loose().is_empty()&&traffic.agents().is_empty());assert!(ids.is_live(id));assert_eq!(host.vehicle.id(),id);
    bridge.refresh_poses_owned(&motion,&mut traffic,&mut host,&Flat).unwrap();assert!(host.pose.origin.into_iter().all(f64::is_finite));
    struct Survey(bool, std::cell::Cell<usize>);
    impl Ground for Survey {
        fn ready(&self, _:f64, _:f64)->bool { self.0 }
        fn height(&self, _:f64, _:f64)->f64 { self.1.set(self.1.get()+1); 0. }
        fn solid(&self, _:f64, _:f64)->bool { false }
    }
    let mut contacts=native_motion_bridge::cycles::NativeCycleContacts::new(graph.budget()).unwrap();
    let mut survey=Survey(false,Default::default());
    let expected=host.pose.render_matrix_f64();
    assert_eq!(bridge.publish_city_picture(&motion,&mut traffic,&mut host,&survey,Some(&mut contacts)).unwrap(),
        native_motion_bridge::PresentationReadiness::SupportUnavailable);
    assert_eq!(host.pose.render_matrix_f64(),expected);
    assert!(bridge.stage_picture(&motion,&mut traffic,&host,&survey).unwrap().is_none());
    survey.0=true;
    let mut consumed=0;
    let staged=bridge.stage_picture(&motion,&mut traffic,&host,&survey).unwrap().unwrap();
    let preflight=survey.1.get();
    assert_eq!(preflight, 2*4);
    assert_eq!(bridge.prepare_cycle_frame(staged,&mut motion,&mut traffic,&mut host,&survey,&mut contacts,
        ||{consumed+=1;Ok(Some(1./60.))},&|_|true,&|_|false).unwrap(),Some(1./60.));
    assert_eq!(consumed,1);
    // Foreground and Police preflight, foreground retention and both owner refreshes.
    assert_eq!(survey.1.get(),5*4);
    assert_eq!(host.pose.render_matrix_f64(),expected);
    assert_eq!(host.vehicle.id(),id);
    assert!(ids.is_live(id));
}

#[test]
fn owned_city_control_and_original_hatch_share_one_hash_and_contact_without_identity_alias() {
    owned_host_contact(true, false);
}
#[test]
fn owned_four_wheel_and_parked_original_keep_actual_keys_without_cycle_effects() {
    owned_host_contact(false, false);
}
#[test]
fn deferred_city_life_runs_after_the_actual_owned_body_pass() {
    owned_host_contact(false, true);
}
fn owned_host_contact(cycle: bool, deferred: bool) {
    use native_motion::Key;
    use native_player_vehicle::NativePlayerVehicle;
    use sop_core::{
        crowd::Look,
        support::Support,
        traffic::CityVehicle,
        two_wheel::Kind,
        vehicle::{self, FourWheelClass},
    };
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
    let vehicle = if cycle {
        CityVehicle::from_restored_cycle(
            graph.budget(),
            &ids,
            Car::from_two_wheel(Kind::Bike, 2., 0., std::f64::consts::PI).unwrap(),
            support,
            "#123456",
        )
        .unwrap()
    } else {
        CityVehicle::from_restored_four_wheel(
            graph.budget(),
            &ids,
            Car::from_profile(
                vehicle::profile(FourWheelClass::Sedan, Some("Schade|Regia|2.0 T")).unwrap(),
                2.,
                0.,
                std::f64::consts::PI,
            )
            .unwrap(),
            support,
            "#123456",
        )
        .unwrap()
    };
    let id = vehicle.id();
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut player = NativePlayerVehicle::default();
    player.prepare_original(&mut game, &Flat).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    if cycle {
        player.take_control(&mut game, transfer, &motion).unwrap();
    } else {
        player
            .adopt_restored_four_wheel(&mut game, transfer, &motion, &Flat, Look::SOURCE_SELF)
            .unwrap();
    }
    game.car.vx = -6.;
    player.advance_parked(&mut game, &Flat, 1. / 60.).unwrap();
    motion
        .advance_loose_guarded(&Flat, 1. / 60., false)
        .unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bodies = player.bodies(&mut game);
    let mut f = input(bodies.game(), &[], &mut offscreen, false);
    f.density.graphics = 0.;
    let mut population = None;
    let admission = native_traffic::VehicleAdmission {
        wardrobe: Default::default(),
        spare_ejections: 0,
    };
    let receipt = if deferred {
        let mut step = bridge
            .step_traffic_owned_deferred(
                &graph,
                &Flat,
                &mut traffic,
                &motion,
                &bodies,
                &mut f,
                &[],
                &mut || 0.5,
                admission,
                &mut |_| false,
            )
            .unwrap();
        population = step.take_population();
        step.receipt()
    } else {
        bridge
            .step_traffic_owned_with_people(
                &graph,
                &Flat,
                &mut traffic,
                &motion,
                &bodies,
                &mut f,
                &[],
                &mut || 0.5,
                &mut |_| false,
            )
            .unwrap()
    };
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
    // Same real active/standing algorithms through the installed bridge; no
    // cycle effects, test traffic adapter, rider constructor or alias is used.
    bridge
        .collide_owned_without_cycles(&mut motion, &mut traffic, &mut bodies, &Flat)
        .unwrap();
    if let Some(population) = population {
        let mut f = input(bodies.game(), &[], &mut offscreen, false);
        f.density.graphics = 0.;
        let mut life = false;
        bridge
            .finish_population(
                &mut traffic,
                &mut motion,
                population,
                &graph,
                &Flat,
                &mut f,
                &mut || 0.5,
                admission,
                &mut |_| false,
                |_, _, motion| {
                    assert_eq!(
                        motion.events().len(),
                        1,
                        "real body contacts precede maintenance"
                    );
                    life = true;
                    Ok(())
                },
            )
            .unwrap();
        assert!(life);
    }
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
    ordinary_contact("hatch", 16., 0.3);
}
#[test]
fn actual_ordinary_van_contact_requires_same_driver_eviction() {
    ordinary_contact("van", 10., 1.4);
}
fn ordinary_contact(kind: &str, speed: f64, offset: f64) {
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
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
    // Both ordinary fixtures are supported. Neither active Traffic
    // cabin admits vacant entry, even after a high-closing release.
    assert_eq!(row["supported_player_four_wheel"], true);
    {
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
    assert!(pose.seated_after_crash && motion.loose()[0].vehicle().crashed_driver());
    assert!(!motion.loose()[0].vehicle().has_empty_cabin());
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
    let survey = Survey(Default::default());
    let probes = |c: &Car| if c.physical.is_some() || c.external_motion.is_some() { 0 } else { 4 };
    let host_probes = probes(&game.car);
    let loose_probes = probes(&motion.vehicle(id).unwrap().car);
    let mut contacts = native_motion_bridge::cycles::NativeCycleContacts::new(g.budget()).unwrap();
    let staged = bridge.stage_picture(&motion, &mut traffic, &game, &survey).unwrap().unwrap();
    assert_eq!(survey.0.get(), host_probes + loose_probes);
    motion.advance_loose_doors(1. / 60., &mut |_| {}).unwrap();
    bridge.prepare_cycle_frame(staged, &mut motion, &mut traffic, &mut game, &survey,
        &mut contacts, || Ok(Some(1. / 60.)), &|_| true, &|_| false).unwrap();
    assert_eq!(survey.0.get(), 3 * host_probes + loose_probes);
    let staged_pose = serde_json::to_value(bridge.loose_poses()).unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    assert_eq!(serde_json::to_value(bridge.loose_poses()).unwrap(), staged_pose);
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
    if kind == "van" {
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
            Error::Occupied
        );
        assert_eq!(motion.loose()[0].vehicle().id(), id);
        assert_eq!(motion.reserved_returns(), 0);
        player.preflight_ordinary_entry(&game,motion.vehicle(id).unwrap(),&Flat,Look::SOURCE_SELF).unwrap();
        let mut transfer=motion.take_for_control(id).unwrap();
        let driver=transfer.vehicle_mut().take_crashed_road_driver().unwrap();
        assert!(transfer.vehicle_mut().take_crashed_road_driver().is_none());
        player.enter_ordinary_traffic(&mut game,transfer,&motion,&Flat,Look::SOURCE_SELF).unwrap();
        assert!(game.boarding.entry_driver);
        player.ordinary_driver_released(driver).unwrap();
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
    standing_contact("hatch");
}
#[test]
fn actual_ordinary_van_standing_contact_seals_only_completed_same_lease_release() {
    standing_contact("van");
}
fn standing_contact(kind: &str) {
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
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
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
    if kind == "van" {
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
                crash: None,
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
    assert!(motion.loose()[0].vehicle().crashed_driver());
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

#[cfg(feature="rapier-physics")]
#[test]
fn pavement_departure_moves_the_same_lease_without_a_stale_wheel_picture() {
    use sop_core::{support::Support,traffic::{ParkedCar,PavementRun,Traffic,source_constructor_profile},vehicle::FourWheelClass};
    let source:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph=DriveGraph::default();
    let _batch=graph.add_batch(serde_json::from_value(source["raws"].clone()).unwrap()).unwrap();
    let edge=graph.edges().iter().find(|e|e.path().length()>50.).unwrap().clone();
    let p=edge.path().at(10.);
    for (class,pictured) in [(FourWheelClass::Van,true),(FourWheelClass::Hatch,false)] {
        let ids=CityIds::new_with_parked_pool(graph.budget(),1024,2416,1).unwrap();
        let pool=ids.parked_pool().unwrap();
        let mut count=pool.reserve_capacity(1).unwrap();
        let(profile,paint)=source_constructor_profile(class,&mut||0.5).unwrap();
        let car=Car::from_profile(profile,p.x+p.ang.sin()*3.,p.y-p.ang.cos()*3.,p.ang).unwrap();
        let mut support=Support::default();
        assert!(support.restore_surface(car.x,car.y,0,0.));
        let transform=sop_core::presentation::car_transform(&car,&support,&Flat).unwrap();
        let mut parked=ParkedCar::from_prepared(&pool,&mut count,car,support,paint).unwrap();
        parked.publish_source_loose().unwrap();
        let id=parked.id();
        let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();
        let mut bridge=NativeMotionBridge::new(graph.budget()).unwrap();
        let mut traffic=Traffic::new(&graph,ids.clone(),Default::default()).unwrap();
        let run=PavementRun::choose(parked.car(),edge.clone(),10.,&mut||0.).unwrap().unwrap();
        let proof=parked.prepare_activation(graph.budget()).unwrap();
        let vehicle=parked.activate(proof).unwrap_or_else(|_|panic!("activation"));
        motion.insert_source_parked(2,vehicle,&pool,&Flat).map_err(|e|e.error).unwrap();
        if pictured{bridge.publish_parked_picture(&motion,id,transform).unwrap();}
        let car=&motion.vehicle(id).unwrap().car;
        let before=[car.x,car.y,car.h,car.vx,car.vy,car.w];
        let adoption=traffic.prepare_pavement(&graph,&pool,id,car,&run,&mut||0.5).unwrap();
        let foreign=CityIds::new_with_parked_pool(graph.budget(),1024,2416,1).unwrap();
        assert!(bridge.take_pavement_vehicle(&mut motion,id,&foreign.parked_pool().unwrap()).is_err());
        assert_eq!(bridge.loose_poses().len(),usize::from(pictured));
        assert!(motion.vehicle(id).is_some());
        let departing=bridge.take_pavement_vehicle(&mut motion,id,&pool).unwrap();
        traffic.adopt_pavement(departing,adoption).unwrap();
        bridge.refresh_loose_wheel_pictures(&motion).unwrap();
        assert!(bridge.loose_poses().is_empty()&&motion.vehicle(id).is_none());
        let a=&traffic.agents()[0];
        let c=&a.vehicle().car;
        assert_eq!([c.x,c.y,c.h,c.vx,c.vy,c.w],before);
        assert!(a.on_pavement()&&a.vehicle().id()==id&&ids.is_live(id));
        assert_eq!(pool.active(),1);
    }
}

#[test]
fn loose_cycle_ground_fit_spans_tick_and_redraw_but_rechecks_lean() {
    use sop_core::{network::GraphBudget, support::Support, traffic::CityVehicle, two_wheel::Kind};
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 32).unwrap();
    let mut support = Support::default();
    support.track(&Flat, 20., 0.);
    let bike = CityVehicle::from_restored_cycle(
        graph.budget(), &ids, Car::from_two_wheel(Kind::Bike, 20., 0., 0.).unwrap(),
        support, "#aabbcc",
    ).unwrap();
    let id = bike.id();
    let mut motion = NativeMotion::with_graph(
        Default::default(), &GraphBudget::new(Default::default()),
    ).unwrap();
    let transfer = motion.reserve_control_return(bike).unwrap();
    motion.return_controlled(transfer).unwrap();
    let mut bridge = NativeMotionBridge::new(&GraphBudget::new(Default::default())).unwrap();
    let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
    let mut contacts = native_motion_bridge::cycles::NativeCycleContacts::new(graph.budget()).unwrap();
    let mut game = Game::default();
    game.refresh_support(&Flat);
    let survey = Survey(Default::default());
    let revision = Some((1, 2));
    traffic.with_picture_ground(revision, |t| {
        bridge.publish_city_picture(&motion, t, &mut game, &survey, Some(&mut contacts))
    }).unwrap();
    assert_eq!(traffic.reused_ground_fits, 1);
    let host_queries = survey.0.get() - 4;
    for drawn in [false, true] {
        let before = survey.0.get();
        let hits = traffic.reused_ground_fits;
        let ready = traffic.with_picture_ground(revision, |t| {
            bridge.stage_picture(&motion, t, &game, &survey)
        }).unwrap().unwrap();
        assert_eq!(traffic.reused_ground_fits, hits + 1);
        assert_eq!(traffic.picture_ground(), None);
        bridge.prepare_cycle_frame(
            ready, &mut motion, &mut traffic, &mut game, &survey, &mut contacts,
            || Ok(Some(1. / 60.)), &|_| drawn, &|_| false,
        ).unwrap();
        // The offscreen bike did not lean. Its first visible clock advances
        // the kickstand lean and must get exactly one new four-height survey.
        assert_eq!(survey.0.get() - before, host_queries + if drawn { 4 } else { 0 });
        assert_eq!(traffic.reused_ground_fits, hits + if drawn { 1 } else { 2 });
        assert_eq!(traffic.picture_ground(), None);
        let bike = motion.vehicle(id).unwrap();
        let fresh = sop_core::presentation::car_transform(&bike.car, &bike.support, &Flat).unwrap();
        assert_eq!(bridge.loose_cycle_poses()[0].transform.render_matrix_f64(),
            fresh.render_matrix_f64());
    }
}

#[test]
fn actual_loose_door_clock_refreshes_same_id_picture_and_owned_handoff() {
    loose_sedan_picture(false);
}

#[test]
fn taken_sedan_picture_retires_before_the_next_wheel_refresh() {
    loose_sedan_picture(true);
}

fn loose_sedan_picture(taken: bool) {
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
    let mut motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let transfer = motion.reserve_control_return(vehicle).unwrap();
    motion.return_controlled(transfer).unwrap();
    let mut traffic = NativeTraffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut bridge = NativeMotionBridge::new(&sop_core::network::GraphBudget::new(Default::default())).unwrap();
    bridge.refresh_poses(&motion, &mut traffic, &Flat).unwrap();
    let transform = bridge.loose_poses()[0].transform;
    assert!(bridge.loose_poses()[0].wheel_picture.unwrap().doors[0] > 0.);
    let mut foreground = Game::default();
    foreground.refresh_support(&Flat);
    let survey = Survey(Default::default());
    let mut contacts = native_motion_bridge::cycles::NativeCycleContacts::new(graph.budget()).unwrap();
    let staged = bridge.stage_picture(&motion, &mut traffic, &foreground, &survey).unwrap().unwrap();
    assert_eq!(survey.0.get(), 8);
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
    bridge.prepare_cycle_frame(staged, &mut motion, &mut traffic, &mut foreground, &survey,
        &mut contacts, || Ok(Some(1. / 60.)), &|_| true, &|_| false).unwrap();
    assert_eq!(survey.0.get(), 16); // no second 4-height survey of the sedan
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
    if taken {
        let retired = motion.retire_mission_loose(id).unwrap();
        assert_eq!(bridge.loose_poses()[0].id, retired.id());
        bridge.retire_taken_picture(&retired).unwrap();
        assert!(bridge.loose_poses().is_empty());
        bridge.refresh_loose_wheel_pictures_owned(&motion, &player.bodies(&mut game)).unwrap();
        assert!(ids.is_live(id));
        drop(retired);
        assert!(!ids.is_live(id));
        return;
    }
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

#[test]
fn actual_bridge_bank_is_prepaid_for_each_scene_candidate_and_released_on_drop(){
    use sop_core::network::{GraphBudget,GraphLimits};
    let bytes=NativeMotionBridge::capacity_bytes();
    let budget=GraphBudget::new(GraphLimits{bytes:bytes*2,..Default::default()});
    let first=NativeMotionBridge::new(&budget).unwrap();assert_eq!(budget.usage().bytes,bytes);
    let candidate=NativeMotionBridge::new(&budget).unwrap();assert_eq!(budget.usage().bytes,bytes*2);
    assert!(NativeMotionBridge::new(&budget).is_err());assert_eq!(budget.usage().bytes,bytes*2);
    drop(candidate);assert_eq!(budget.usage().bytes,bytes);drop(first);assert_eq!(budget.usage().bytes,0);
    println!("actual bridge whole owner={bytes}B, old+candidate={}B",bytes*2);
}
