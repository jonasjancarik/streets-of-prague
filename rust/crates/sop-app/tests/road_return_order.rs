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

#[test]
fn actual_parked_moving_stop_reenters_same_motion_only_with_its_pending_import(){
 use sop_core::{driving::ExternalMotion,traffic::ParkedCar};
 let graph=DriveGraph::default();let ids=CityIds::new_with_parked_pool(graph.budget(),8,1,2).unwrap();let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(2).unwrap();
 let make=|x,room:&mut _|{let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),x,0.,0.).unwrap();ParkedCar::from_prepared(&pool,room,car,Support::default(),"#123456").unwrap()};
 let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();let mut parked=make(20.,&mut room);parked.publish_source_loose().unwrap();let id=parked.id();let ordinal=pool.source_loose_scope().unwrap().position(parked.car().source_loose()).unwrap();
 motion.source_parked_ready(2,&parked,&pool,&Flat).unwrap();let proof=parked.prepare_activation(graph.budget()).unwrap();motion.insert_source_parked(2,parked.activate(proof).ok().unwrap(),&pool,&Flat).unwrap();
 // Another Source lease already in Motion remains disjoint and unchanged.
 let mut other=make(40.,&mut room);other.publish_source_loose().unwrap();let other_id=other.id();let p=other.prepare_activation(graph.budget()).unwrap();motion.insert_source_parked(2,other.activate(p).ok().unwrap(),&pool,&Flat).unwrap();
 let mut ordinary=motion.retire_mission_loose(other_id).unwrap();ordinary.car.vx=2.;
 let rejected=motion.insert_source_parked(2,ordinary,&pool,&Flat).err().unwrap();assert_eq!(rejected.error,sop_app::road_motion::Error::Provider);let mut ordinary=rejected.vehicle;ordinary.car.vx=0.;motion.insert_source_parked(2,ordinary,&pool,&Flat).unwrap();
 let mut active=motion.retire_mission_loose(id).unwrap();active.car.vx=2.;active.car.w=0.1;
 active.car.external_motion=Some(ExternalMotion{wheel_count:4,owner:2,sequence:7,linear_velocity:[2.,0.,0.],angular_velocity:[0.,0.1,0.],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
 let velocity=(active.car.vx,active.car.vy,active.car.w,active.car.external_motion);
 let stop=active.car.prepare_external_stop(graph.budget(),Some(id),2,3,Some(0.5)).unwrap();active.car.apply_external_stop(stop,Some(id),2,3).unwrap();
 let parked=ParkedCar::restore_stopped(active,&pool,3).ok().unwrap();assert!(parked.car().requires_external_import());assert!(sop_core::driving::native_coast::moving(parked.car()));
 motion.source_parked_ready(3,&parked,&pool,&Flat).unwrap();let p=parked.prepare_activation(graph.budget()).unwrap();let active=parked.activate(p).ok().unwrap();
 // Wrong epoch, changed state or a consumed import never authorize publication.
 let mut wrong=active.car.clone();assert!(!wrong.stopped_external_matches(Some(id),4));wrong.vx+=1.;assert!(!wrong.stopped_external_matches(Some(id),3));
 assert!(!active.car.stopped_external_matches(Some(other_id),3));
 let refused=motion.insert_source_parked(4,active,&pool,&Flat).err().unwrap();assert_eq!(refused.error,sop_app::road_motion::Error::Provider);assert!(refused.vehicle.car.stopped_external_matches(Some(id),3));
 let mut changed=refused.vehicle;changed.car.vx+=1.;let refused=motion.insert_source_parked(3,changed,&pool,&Flat).err().unwrap();assert_eq!(refused.error,sop_app::road_motion::Error::Provider);let mut same=refused.vehicle;same.car.vx-=1.;
 let published=motion.insert_source_parked(3,same,&pool,&Flat);assert!(published.is_ok(),"same preflight/publication witness refused: {:?}",published.err().map(|e|e.error));
 let car=&motion.vehicle(id).unwrap().car;assert_eq!((car.vx,car.vy,car.w,car.external_motion),velocity);assert!(car.stopped_external_matches(Some(id),3));assert_eq!(pool.source_loose_scope().unwrap().position(car.source_loose()).unwrap(),ordinal);
 assert!(motion.vehicle(other_id).is_some()&&ids.is_live(other_id)&&ids.is_live(id));assert_eq!(motion.loose().iter().map(|v|v.vehicle().id()).collect::<Vec<_>>(),vec![other_id,id]);
 // Consuming the one existing import is reserved for the real Scene ack.
 let car=&motion.vehicle(id).unwrap().car;car.claim_external_stop(Some(id),3).unwrap();assert!(car.claim_external_stop(Some(id),3).is_err());
 let consumed=motion.retire_mission_loose(id).unwrap();assert!(motion.insert_source_parked(3,consumed,&pool,&Flat).is_err());assert!(motion.vehicle(other_id).is_some());
}
#[test]
fn actual_stopped_loose_waits_for_matching_scene_import_without_second_mover(){
 use sop_core::{driving::ExternalMotion,traffic::ParkedCar};use sop_app::road_motion::Error;
 for case in 0..8{
  let graph=DriveGraph::default();let ids=CityIds::new_with_parked_pool(graph.budget(),8,1,1).unwrap();let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(1).unwrap();
  let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),20.,0.,0.).unwrap();let mut parked=ParkedCar::from_prepared(&pool,&mut room,car,Support::default(),"#123456").unwrap();parked.publish_source_loose().unwrap();let id=parked.id();let foreign=CityIds::new(graph.budget(),1).unwrap();let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();assert_eq!(motion.source_parked_ready(2,&parked,&foreign,&Flat),Err(Error::Provider));let p=parked.prepare_activation(graph.budget()).unwrap();motion.insert_source_parked(2,parked.activate(p).ok().unwrap(),&pool,&Flat).unwrap();
  let original=ExternalMotion{wheel_count:4,owner:2,sequence:7,linear_velocity:[2.,0.,0.],angular_velocity:[0.,0.1,0.],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false};
  let c=&mut motion.vehicle_mut(id).unwrap().car;c.vx=2.;c.w=0.1;c.external_motion=Some(original);
  if case!=4{let proof_id=if case==5{None}else{Some(id)};let stop=c.prepare_external_stop(graph.budget(),proof_id,2,3,Some(0.5)).unwrap();c.apply_external_stop(stop,proof_id,2,3).unwrap();}
  if case==2{c.vx+=1.;}if case==3{c.claim_external_stop(Some(id),3).unwrap();}
  let owner=if case==1{4}else{3};let before=(c.x,c.y,c.h,c.vx,c.vy,c.w,c.external_motion);let ordinal=pool.source_loose_scope().unwrap().position(c.source_loose()).unwrap();if case!=6{motion.queue_car_contacts_iter(if case==7{2}else{owner},if case==7{7}else{1},std::iter::empty()).unwrap();}
  let result=motion.advance_loose_guarded(&Flat,1./60.,false);
  if case!=0{assert_eq!(result,Err(Error::Sequence),"unproven stopped state case{case} must refuse");continue;}
  assert_eq!(result,Ok(true),"exact pending stopped import must hold rather than rejecting historical receipt");let v=&motion.loose()[0];assert!(v.held()&&!v.active_this_step());assert_eq!(motion.counters().moved,0);let c=&v.vehicle().car;assert_eq!((c.x,c.y,c.h,c.vx,c.vy,c.w,c.external_motion),before);assert!(c.stopped_external_matches(Some(id),3));assert_eq!(pool.source_loose_scope().unwrap().position(c.source_loose()).unwrap(),ordinal);assert!(pool.is_live(id));motion.finish_frame_without_contacts().unwrap();
  // The actual once-only import claim and fresh new-Scene receipt release the hold.
  let c=&mut motion.vehicle_mut(id).unwrap().car;c.claim_external_stop(Some(id),3).unwrap();c.external_motion=Some(ExternalMotion{owner:3,sequence:2,..original});c.finish_external_stop(Some(id),3).unwrap();motion.queue_car_contacts_iter(3,2,std::iter::empty()).unwrap();assert_eq!(motion.advance_loose_guarded(&Flat,1./60.,false),Ok(true));assert!(!motion.loose()[0].held()&&motion.loose()[0].active_this_step());assert_eq!(motion.counters().moved,0);assert!(!motion.vehicle(id).unwrap().car.requires_external_import());motion.finish_frame_without_contacts().unwrap();assert!(ids.is_live(id));
 }
}
#[test]
fn actual_reset_source_life_retires_only_its_live_picture_before_scatter_hold(){
 use sop_app::road_motion::{Error,TrafficAccess,StandingTrafficAccess,Candidates,StandingCircles};
 use sop_core::{city_identity::CityActorId,driving::{ExternalMotion,VehicleKind}};
 struct EmptyTraffic;
 impl TrafficAccess for EmptyTraffic{fn candidates(&self,_:[f64;2],_:f64,_:&mut Candidates)->Result<(),Error>{Ok(())}fn vehicle(&self,_:CityActorId)->Option<&CityVehicle>{None}fn vehicle_mut(&mut self,_:CityActorId)->Option<&mut CityVehicle>{None}fn take_for_shunt(&mut self,_:CityActorId)->Option<CityVehicle>{None}}
 impl StandingTrafficAccess for EmptyTraffic{fn traffic_actors(&self,_:&mut Candidates)->Result<(),Error>{Ok(())}fn resting_circles(&self,_:[f64;2],_:f64,_:&mut StandingCircles)->Result<(),Error>{Ok(())}}
 for two in [false,true]{
  let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),2).unwrap();let foreign=CityIds::new(graph.budget(),2).unwrap();let foreign_lease=foreign.allocate().unwrap();
  let make=|x|{let car=if two{Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,x,0.,0.).unwrap()}else{Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),x,0.,0.).unwrap()};if two{CityVehicle::from_restored_cycle(graph.budget(),&ids,car,Support::default(),"#123456").unwrap()}else{CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,Support::default(),"#123456").unwrap()}};
  let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();let retiring=make(-4149.);let id=retiring.id();let kind=retiring.car.kind();motion.insert_source_loose(retiring,&ids,&Flat).unwrap();let other=make(30.);let other_id=other.id();motion.insert_source_loose(other,&ids,&Flat).unwrap();let ordinal=ids.source_loose_scope().unwrap().position(motion.vehicle(id).unwrap().car.source_loose()).unwrap();
  // These are the accepted identity/kind/role records consumed by the REAL bridge.
  let mut pictures=vec![(id,kind,true),(other_id,kind,true)];
  assert_eq!(foreign_lease.id(),id);assert!(foreign.is_live(id));assert!(motion.loose_picture_retirement(id,&foreign).is_err());
  let proof=motion.loose_picture_retirement(id,&ids).unwrap();proof.check(pictures.iter().copied()).unwrap();proof.check(std::iter::empty()).unwrap();assert_eq!(proof.check([(id,kind,true),(id,kind,true)].into_iter()),Err(Error::Provider));assert_eq!(proof.check([(id,kind,false)].into_iter()),Err(Error::Provider));assert_eq!(proof.check([(id,VehicleKind::FourWheel(FourWheelClass::Hatch),true)].into_iter()),Err(Error::Provider));drop(proof);
  let c=&mut motion.vehicle_mut(id).unwrap().car;let historic=ExternalMotion{wheel_count:if two{2}else{4},owner:2,sequence:77,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:if two{[true,true,false,false]}else{[true;4]},suspension_length:if two{[0.1,0.1,0.,0.]}else{[0.1;4]},up:1.,sleeping:false};c.external_motion=Some(historic);let stop=c.prepare_external_stop(graph.budget(),Some(id),2,3,Some(0.5)).unwrap();c.apply_external_stop(stop,Some(id),2,3).unwrap();let before=(c.x,c.y,c.vx,c.vy,c.w);
  let mut game=Game::default();game.reset();game.car_support.track(&Flat,game.car.x,game.car.y);let mut traffic=EmptyTraffic;
  for sequence in 1..=16{
   if sequence>=2{let c=&mut motion.vehicle_mut(id).unwrap().car;if sequence==2{c.claim_external_stop(Some(id),3).unwrap();}c.external_motion=Some(ExternalMotion{owner:3,sequence,..historic});if sequence==2{c.finish_external_stop(Some(id),3).unwrap();}}
   motion.vehicle_mut(other_id).unwrap().car.external_motion=Some(ExternalMotion{owner:3,sequence,..historic});
   game.tick_with_options(&Flat,Default::default(),1./60.,Default::default());motion.queue_car_contacts_iter(3,sequence,std::iter::empty()).unwrap();motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();motion.collide(&mut game,&mut traffic,&Flat).unwrap();motion.collide_standing_owned_without_cycles(&mut game,&mut traffic,&Flat).unwrap();assert!(!motion.frame_pending());assert_eq!(motion.counters().moved,0);assert_eq!(ids.source_loose_scope().unwrap().position(motion.vehicle(id).unwrap().car.source_loose()).unwrap(),ordinal);
  }
  assert!((game.elapsed-16./60.).abs()<1e-12);let c=&motion.vehicle(id).unwrap().car;assert_eq!((c.x,c.y,c.vx,c.vy,c.w),before);
  assert!(motion.source_loose_life_ready(2109).unwrap());let mut standing=motion.source_loose_standing(id).unwrap();assert_eq!(standing.round(sop_app::road_motion::loose_life::Observation::car(c,false,[game.walker.x,game.walker.y],false,true)),Some(sop_app::road_motion::loose_life::Removal::Far));
  // Preflight and retire the accepted picture WHILE this genuine lease is alive.
  let proof=motion.loose_picture_retirement(id,&ids).unwrap();proof.check(pictures.iter().copied()).unwrap();pictures.retain(|(picture,_,_)|!proof.matches(*picture));drop(proof);let retained=motion.retire_mission_loose(id).unwrap();motion.source_loose_life_complete(2109).unwrap();assert!(ids.is_live(id));assert_eq!(pictures,vec![(other_id,kind,true)]);assert!(motion.loose_picture_retirement(id,&ids).is_err());
  // A held scatter may refresh this previous picture before another fixed step.
  assert!(!motion.source_loose_life_ready(2109).unwrap());motion.loose_picture_retirement(other_id,&ids).unwrap().check(pictures.iter().copied()).unwrap();assert!(motion.fatal().is_none());drop(retained);
  let new=make(-4149.);let new_id=new.id();assert_eq!(new_id.slot(),id.slot());assert_ne!(new_id.generation(),id.generation());motion.insert_source_loose(new,&ids,&Flat).unwrap();let proof=motion.loose_picture_retirement(new_id,&ids).unwrap();assert_eq!(proof.check([(id,kind,true)].into_iter()),Err(Error::Provider));proof.check(std::iter::empty()).unwrap();drop(proof);
  // A currently borrowed/hosted actual body cannot be retired as loose.
  let transfer=motion.take_for_control(new_id).unwrap();assert!(motion.loose_picture_retirement(new_id,&ids).is_err());motion.return_cancelled_entry(transfer).unwrap();motion.loose_picture_retirement(new_id,&ids).unwrap().check(std::iter::empty()).unwrap();assert!(ids.is_live(other_id)&&ids.is_live(new_id));assert_eq!(motion.loose().iter().map(|v|v.vehicle().id()).collect::<Vec<_>>(),vec![other_id,new_id]);
 }
}

#[test]
fn actual_sleeping_parked_readback_is_not_a_legacy_mover_but_contacts_still_run_first(){
 use sop_app::road_motion::{Error,TrafficAccess,StandingTrafficAccess,Candidates,StandingCircles,Body,CarContact,ExternalResponse,PairPhase};
 use sop_core::{city_identity::CityActorId,driving::{ExternalMotion,body_contact},traffic::ParkedCar};
 struct ParkedQuery{car:ParkedCar}
 impl TrafficAccess for ParkedQuery{
  fn candidates(&self,_:[f64;2],_:f64,out:&mut Candidates)->Result<(),Error>{out.push(Key::City(self.car.id()))}
  fn resting_body(&self,id:CityActorId)->Result<Option<Body<'_>>,Error>{Ok((id==self.car.id()).then(||Body{car:self.car.car(),support:self.car.support(),held:false,transform:Some(sop_core::presentation::car_transform(self.car.car(),self.car.support(),&Flat).unwrap())}))}
  fn vehicle(&self,_:CityActorId)->Option<&CityVehicle>{None}
  fn vehicle_mut(&mut self,_:CityActorId)->Option<&mut CityVehicle>{None}
  fn take_for_shunt(&mut self,_:CityActorId)->Option<CityVehicle>{None}
 }
 impl StandingTrafficAccess for ParkedQuery{
  fn traffic_actors(&self,_:&mut Candidates)->Result<(),Error>{Ok(())}
  fn resting_circles(&self,_:[f64;2],_:f64,_:&mut StandingCircles)->Result<(),Error>{Ok(())}
 }
 // Genuine captured Source profiles/XY/headings from R198 Scene2step853,
 // candidate1076/1077. The flat support isolates the actual mover/contact seam;
 // the frozen failure did not identify its thrown pair, so this is not that claim.
 for (sleeping,linear,angular,expect_active) in [(true,[0.;3],[0.;3],false),(false,[0.;3],[0.;3],true),(true,[1e-8,0.,0.],[0.;3],true),(true,[0.;3],[0.,1e-8,0.],true)]{
  let graph=DriveGraph::default();let ids=CityIds::new_with_parked_pool(graph.budget(),8,1,2).unwrap();let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(2).unwrap();
  let make=|class,name,point:[f64;2],heading,room:&mut _|{let car=Car::from_profile(vehicle::profile(class,Some(name)).unwrap(),point[0],point[1],heading).unwrap();let mut support=Support::default();support.track(&Flat,car.x,car.y);ParkedCar::from_prepared(&pool,room,car,support,"#123456").unwrap()};
  let mut a=make(FourWheelClass::Sedan,"Schade|Regia|2.0 T",[-4192.136836468716,2240.7588303204534],-0.062318787974713574,&mut room);a.publish_source_loose().unwrap();let id=a.id();
  let b=make(FourWheelClass::Hatch,"Hanbit|Dalia|1.4",[-4189.955582437952,2238.828299085592],-0.05717939982919919,&mut room);let other=b.id();let before_b=serde_json::to_value(b.car()).unwrap();
  assert!(body_contact::touching(&a.car().collision_circles().unwrap(),&b.car().collision_circles().unwrap()),"actual captured Source circle overlap");
  // Cancelling a prepaid promotion leaves the original logical lease intact.
  let credit=graph.budget().usage().bytes;let cancelled=b.prepare_activation(graph.budget()).unwrap();drop(cancelled);assert_eq!(graph.budget().usage().bytes,credit);assert!(pool.is_live(other));
  let mut motion=NativeMotion::with_graph(Default::default(),graph.budget()).unwrap();let proof=a.prepare_activation(graph.budget()).unwrap();motion.insert_source_parked(2,a.activate(proof).ok().unwrap(),&pool,&Flat).unwrap();
  let external=ExternalMotion{wheel_count:4,owner:2,sequence:853,linear_velocity:linear,angular_velocity:angular,wheel_rotation:[1.,2.,3.,4.],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping};
  let car=&mut motion.vehicle_mut(id).unwrap().car;car.external_motion=Some(external);car.vx=linear[0];car.vy=-linear[2];car.w=angular[1];let before_a=serde_json::to_value(&*car).unwrap();let ordinal=pool.source_loose_scope().unwrap().position(car.source_loose()).unwrap();
  let mut game=Game::default();game.reset();game.car.external_motion=Some(external);game.car_support.track(&Flat,game.car.x,game.car.y);let before_game=serde_json::to_value(&game.car).unwrap();let mut query=ParkedQuery{car:b};
  let hit=CarContact{source:Key::Foreground,other:Key::City(id),contact:body_contact::Contact{hit:0.5,point:[0.,0.],normal:[1.,0.],impulse:false},impulse:[0.;2],response:ExternalResponse::AlreadySolved,incoming_velocity:[0.;2],other_velocity:[0.;2]};
  motion.queue_car_contacts_iter(2,853,std::iter::once(Some(hit))).unwrap();motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();
  assert_eq!(motion.loose()[0].active_this_step(),expect_active);assert_eq!(motion.loose()[0].settled(),!expect_active);assert_eq!(motion.counters().moved,0);
  let mut phases=Vec::new();let outcome=motion.collide_owned_without_cycles_with_contacts(&mut game,&mut query,&Flat,&mut|_,_,_,notice|{phases.push(notice.phase);Ok(())});
  assert_eq!(phases,vec![PairPhase::Preflight,PairPhase::Resolved],"actual solved-contact callbacks precede ordinary mover enumeration even while asleep");
  assert_eq!(motion.events().len(),1);assert_eq!(motion.events()[0].a,Key::Foreground);assert_eq!(motion.events()[0].b,Key::City(id));
  if expect_active{assert_eq!(outcome,Err(Error::DormantContact),"awake/nonzero owner still requires real dormant promotion");}else{outcome.unwrap();motion.collide_standing_owned_without_cycles(&mut game,&mut query,&Flat).unwrap();assert!(!motion.frame_pending());assert!(motion.fatal().is_none());}
  assert_eq!(serde_json::to_value(&motion.vehicle(id).unwrap().car).unwrap(),before_a,"no second solver or altered wheel/velocity receipt");assert_eq!(serde_json::to_value(query.car.car()).unwrap(),before_b);assert_eq!(serde_json::to_value(&game.car).unwrap(),before_game);assert!(pool.is_live(id)&&pool.is_live(other));assert_eq!(pool.source_loose_scope().unwrap().position(motion.vehicle(id).unwrap().car.source_loose()).unwrap(),ordinal);
  if !expect_active{
   // Pre-solve853 must protect this exact canonical overlap even while its
   // retained finite source is asleep. No allocation, wake or broad sweep.
   let used=graph.budget().usage().bytes;let counters=(motion.counters().queries,motion.counters().candidates,motion.counters().pairs,motion.counters().standing_work);
   assert!(motion.sleeping_parked_contact_relevant(2,&query.car,&pool).unwrap());
   {
    let mut scan = motion.sleeping_parked_contacts(2, &pool);
    let x = query.car.car().x;
    for offset in [0., 8., 7., -20., 0.] {
     query.car.car_mut().x = x + offset;
     assert_eq!(scan(&query.car), motion.sleeping_parked_contact_relevant(2, &query.car, &pool));
    }
    // Even after a complete miss, the target itself is never prevalidated.
    query.car.car_mut().x = f64::NAN;
    assert!(matches!(scan(&query.car), Err(Error::Contact(_))));
    query.car.car_mut().x = x;
    assert_eq!(scan(&query.car), Ok(true));
   }
   {
    let x = query.car.car().x;
    query.car.car_mut().x = x + 20.;
    let mut stale = motion.sleeping_parked_contacts(3, &pool);
    assert_eq!(stale(&query.car), Err(Error::Sequence));
    assert_eq!(stale(&query.car), Err(Error::Sequence));
    query.car.car_mut().x = x;
   }
   assert_eq!(graph.budget().usage().bytes,used);assert_eq!((motion.counters().queries,motion.counters().candidates,motion.counters().pairs,motion.counters().standing_work),counters);
   let x=query.car.car().x;query.car.car_mut().x=x+7.;assert!(!motion.sleeping_parked_contact_relevant(2,&query.car,&pool).unwrap());query.car.car_mut().x=x;
   let height=motion.vehicle(id).unwrap().support.height;motion.vehicle_mut(id).unwrap().support.height=Some(4.);assert!(!motion.sleeping_parked_contact_relevant(2,&query.car,&pool).unwrap());motion.vehicle_mut(id).unwrap().support.height=height;
   assert_eq!(motion.sleeping_parked_contact_relevant(3,&query.car,&pool),Err(Error::Sequence));
   let foreign=CityIds::new_with_parked_pool(graph.budget(),8,1,2).unwrap();assert_eq!(motion.sleeping_parked_contact_relevant(2,&query.car,&foreign.parked_pool().unwrap()),Err(Error::Provider));
   // Existing prepaid proof cannot activate another generation of the same
   // numeric slot. Rejection retains the new owner and refunds old credit.
   {let start=graph.budget().usage().bytes;let generations=CityIds::new_with_parked_pool(graph.budget(),1,0,1).unwrap();let p=generations.parked_pool().unwrap();let mut room=p.reserve_capacity(1).unwrap();let source=ParkedCar::from_prepared(&p,&mut room,query.car.car().clone(),Support::default(),"#123456").unwrap();let old=source.id();let stale=source.prepare_activation(graph.budget()).unwrap();drop(source);let mut next=p.reserve_capacity(1).unwrap();let source=ParkedCar::from_prepared(&p,&mut next,query.car.car().clone(),Support::default(),"#123456").unwrap();assert_eq!(source.id().slot(),old.slot());assert_ne!(source.id().generation(),old.generation());assert!(!source.activation_matches(&stale));let rejected=source.activate(stale).err().unwrap();assert!(p.is_live(rejected.car.id()));drop(rejected);drop(next);drop(room);drop(p);drop(generations);assert_eq!(graph.budget().usage().bytes,start);}
   // The Native Registry performs these same existing prepay/publish steps
   // BEFORE the sole854 solve; it never mutates a dormant query as a fallback.
   motion.source_parked_ready(2,&query.car,&pool,&Flat).unwrap();let credit=graph.budget().usage().bytes;let cancelled=query.car.prepare_activation(graph.budget()).unwrap();drop(cancelled);assert_eq!(graph.budget().usage().bytes,credit);assert!(pool.is_live(other));assert!(motion.sleeping_parked_contact_relevant(2,&query.car,&pool).unwrap(),"same callback can plan again after genuine cancellation");
   let proof=query.car.prepare_activation(graph.budget()).unwrap();let b=query.car.activate(proof).ok().unwrap();assert_eq!(b.id(),other);assert_eq!(serde_json::to_value(&b.car).unwrap(),before_b);motion.insert_source_parked(2,b,&pool,&Flat).unwrap();
   struct ActiveQueries{keys:[CityActorId;2]}
   impl TrafficAccess for ActiveQueries{fn candidates(&self,_:[f64;2],_:f64,out:&mut Candidates)->Result<(),Error>{for id in self.keys{out.push(Key::City(id))?;}Ok(())}fn vehicle(&self,_:CityActorId)->Option<&CityVehicle>{None}fn vehicle_mut(&mut self,_:CityActorId)->Option<&mut CityVehicle>{None}fn take_for_shunt(&mut self,_:CityActorId)->Option<CityVehicle>{None}}
   impl StandingTrafficAccess for ActiveQueries{fn traffic_actors(&self,_:&mut Candidates)->Result<(),Error>{Ok(())}fn resting_circles(&self,_:[f64;2],_:f64,_:&mut StandingCircles)->Result<(),Error>{Ok(())}}
   let mut active=ActiveQueries{keys:[id,other]};let awake=ExternalMotion{sequence:854,sleeping:false,..external};motion.vehicle_mut(id).unwrap().car.external_motion=Some(awake);motion.vehicle_mut(other).unwrap().car.external_motion=Some(ExternalMotion{sequence:854,..external});game.car.external_motion=Some(awake);
   let before=motion.loose().iter().map(|v|serde_json::to_value(&v.vehicle().car).unwrap()).collect::<Vec<_>>();
   motion.queue_car_contacts_iter(2,854,std::iter::empty()).unwrap();motion.advance_loose_guarded(&Flat,1./60.,false).unwrap();assert!(motion.loose()[0].active_this_step());assert!(!motion.loose()[0].settled());
   motion.collide_owned_without_cycles(&mut game,&mut active,&Flat).unwrap();motion.collide_standing_owned_without_cycles(&mut game,&mut active,&Flat).unwrap();assert!(!motion.frame_pending());assert!(motion.fatal().is_none());assert!(motion.events().is_empty());assert_eq!(motion.loose().iter().map(|v|serde_json::to_value(&v.vehicle().car).unwrap()).collect::<Vec<_>>(),before);assert_eq!(motion.loose().iter().map(|v|v.vehicle().id()).collect::<Vec<_>>(),vec![id,other]);assert!(pool.is_live(id)&&pool.is_live(other));
  }
 }
}
