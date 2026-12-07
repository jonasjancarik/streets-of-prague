//! Production shared cabin/lease order under the real Source retirement splice.
use sop_app::{road_motion::{HostBodies,Key,NativeMotion},road_player::{NativePlayerVehicle,CabinProgress}};
use sop_core::{city_identity::CityIds,driving::Car,network::DriveGraph,play::{Game,Ground},crowd::Look,support::Support,traffic::CityVehicle,vehicle::{self,FourWheelClass}};
struct Flat;
impl Ground for Flat{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
#[test]
fn actual_out_rise_retirement_keeps_live_return_rank_before_later_appends(){
 for (later,cancel) in [(false,false),(true,false),(false,true),(true,true)]{
  let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),16).unwrap();
  let mut motion=NativeMotion::with_graph(Default::default(),&sop_core::network::GraphBudget::new(Default::default())).unwrap();
  let make=|x|{let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),x,0.,0.).unwrap();CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,Support::default(),"#123456").unwrap()};
  let mut earlier=Vec::new();for x in [60.,80.]{let v=make(x);earlier.push(v.id());motion.insert_source_loose(v,&ids,&Flat).unwrap();}
  let mut game=Game::default();let mut player=NativePlayerVehicle::default();player.prepare_original(&mut game,&Flat).unwrap();
  let v=make(20.);let id=v.id();let transfer=motion.reserve_control_return(v).unwrap();player.adopt_restored_four_wheel(&mut game,transfer,&motion,&Flat,Look::SOURCE_SELF).unwrap();
  player.interact_owned_cabin(&mut game,&mut motion,&Flat).unwrap();
  for _ in 0..180{player.prepare_boarding_step(&game,&motion).unwrap();game.tick_with_options(&Flat,Default::default(),1./60.,player.play_options(Default::default()));player.reconcile_boarding(&mut game,&mut motion).unwrap();if !game.driving&&game.boarding.active(){break;}}
  assert!(!game.driving&&game.boarding.active());assert_eq!(player.bodies(&mut game).borrowed_loose_index(Key::City(id)),Some(2));
  drop(motion.retire_mission_loose(earlier[0]).unwrap());
  let appended=if later{let v=make(100.);let id=v.id();motion.insert_source_loose(v,&ids,&Flat).unwrap();Some(id)}else{None};
  let foreign=CityIds::new(graph.budget(),1).unwrap();let foreign_scope=foreign.source_loose_scope().unwrap();
  assert!(motion.source_return_index(&foreign_scope,&game.car).is_err(),"foreign issuer cannot authenticate this hosted body");
  if cancel{player.cancel_for_script(&mut game,&mut motion).unwrap();}else{player.prepare_cabin_source_order(&game,&motion).unwrap();}
  if !cancel{let position=player.bodies(&mut game).borrowed_loose_index(Key::City(id)).unwrap();
  println!("actual OutRise later={later},borrowed={position},live_loose={}",motion.loose().len());
  // NativeMotionBridge::prepare_external rejects position>external.len at685.
  // With a later append, stale position can fit yet silently reorder the body.
  assert!(position<=motion.loose().len(),"exact deferred bridge Ownership precondition");assert_eq!(position,1);
  for _ in 0..180{player.prepare_boarding_step(&game,&motion).unwrap();game.tick_with_options(&Flat,Default::default(),1./60.,player.play_options(Default::default()));if matches!(player.reconcile_boarding(&mut game,&mut motion).unwrap(),CabinProgress::Returned{..}){break;}}}
  let expected=if let Some(extra)=appended{vec![earlier[1],id,extra]}else{vec![earlier[1],id]};assert_eq!(motion.loose().iter().map(|v|v.vehicle().id()).collect::<Vec<_>>(),expected);
  assert!(player.city_id().is_none()&&!game.driving);assert_eq!(motion.reserved_returns(),0);assert!(ids.is_live(id));
 }
}

#[test]
fn actual_early_entry_cancel_keeps_marker_and_middle_order_without_first_tick(){
 let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),8).unwrap();
 let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();let mut order=Vec::new();
 for x in [60.,0.,80.]{let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),x,0.,0.).unwrap();let v=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,Support::default(),"#123456").unwrap();order.push(v.id());motion.insert_source_loose(v,&ids,&Flat).unwrap();}
 let mut game=Game::default();game.car.x=40.;let mut player=NativePlayerVehicle::default();player.prepare_original(&mut game,&Flat).unwrap();
 let v=motion.vehicle(order[1]).unwrap();let door=v.car.interaction_geometry.doors[0];[game.walker.x,game.walker.y]=v.car.interaction_vehicle().beside(door,0.55);game.walker_support.track(&Flat,game.walker.x,game.walker.y);
 player.interact_selected_cabin(&mut game,&mut motion,&Flat,Some(Key::City(order[1])),Look::SOURCE_SELF,&mut|_|true).unwrap();
 assert!(!game.driving&&game.boarding.active()&&game.car.source_loose().is_member());let elapsed=game.elapsed;
 drop(motion.retire_mission_loose(order[0]).unwrap());player.prepare_cabin_source_order(&game,&motion).unwrap();assert_eq!(player.bodies(&mut game).borrowed_loose_index(Key::City(order[1])),Some(0));
 player.cancel_for_script(&mut game,&mut motion).unwrap();assert_eq!(game.elapsed,elapsed);assert_eq!(motion.loose().iter().map(|v|v.vehicle().id()).collect::<Vec<_>>(),vec![order[1],order[2]]);assert_eq!(motion.reserved_returns(),0);assert!(player.city_id().is_none());
}
