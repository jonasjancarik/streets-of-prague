use super::*;
use crate::native_mission_fire::{FireJobs,Ignition};
use sop_core::{city_identity::CityIds,network::DriveGraph,support::Support,traffic::CityVehicle,vehicle};
struct World;
impl Ground for World{fn ready(&self,_:f64,_:f64)->bool{true}fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
struct Effects{checks:usize}
impl FireJobs for Effects{
 fn ready(&self,e:u64)->Result<(),mission::Error>{if e==7{Ok(())}else{Err(mission::Error::Invalid("fixture epoch"))}}
 fn contains(&self,_:Key)->bool{self.checks>0}
 fn spawn_ready(&self,e:u64)->Result<(),mission::Error>{self.ready(e)}
 fn preflight(&self,e:u64,_:Key,_:&sop_core::driving::Car,s:&Support)->Result<(),mission::Error>{self.ready(e)?;if s.height!=Some(0.){return Err(mission::Error::Unready("fixture support"));}Ok(())}
 fn check(&mut self,e:u64,k:Key,c:&sop_core::driving::Car,s:&Support)->Result<(),mission::Error>{self.preflight(e,k,c,s)?;assert_eq!(c.damage,95.);self.checks+=1;Ok(())}
 fn offscreen(&self,_:[f64;2])->bool{false}
 fn preflight_remove(&self,_:u64,_:Key,_:&NativeMotion,_:&NativeTraffic)->Result<(),mission::Error>{panic!("existing car is never removed")}
 fn remove(&mut self,_:u64,_:Key,_:&mut NativeMotion,_:&mut NativeTraffic)->Result<(),mission::Error>{panic!("existing car is never removed")}
}
#[test]
fn fire_ignition_preflights_epoch_and_support_then_changes_only_same_actual_car_damage(){
 let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),4).unwrap();let mut support=Support::default();support.place(&World,20.,0.,0);
 let car=sop_core::driving::Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),20.,0.,0.).unwrap();
 let v=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,support,"#112233").unwrap();let key=Key::City(v.id());
 let mut motion=NativeMotion::new(crate::native_motion::Limits{loose:4,slots:4,candidates:8,pairs:16,events:32}).unwrap();motion.insert_source_loose(v,&ids,&World).unwrap();
 let mut host=sop_core::play::Game::default();let mut effects=Effects{checks:0};let car=&motion.vehicle(match key{Key::City(id)=>id,_=>unreachable!()}).unwrap().car;let before=[car.x,car.y,car.h,car.vx,car.vy];
 let bad=Ignition::new(key,car);assert!(commit_ignition(8,&mut host,&mut motion,&mut effects,bad).is_err());assert_eq!(effects.checks,0);assert_eq!(motion.vehicle(match key{Key::City(id)=>id,_=>unreachable!()}).unwrap().car.damage,0.);
 let proof=Ignition::new(key,&motion.vehicle(match key{Key::City(id)=>id,_=>unreachable!()}).unwrap().car);commit_ignition(7,&mut host,&mut motion,&mut effects,proof).unwrap();
 let actual=motion.vehicle(match key{Key::City(id)=>id,_=>unreachable!()}).unwrap();assert_eq!(actual.car.damage,95.);assert_eq!(before,[actual.car.x,actual.car.y,actual.car.h,actual.car.vx,actual.car.vy]);assert_eq!(effects.checks,1);assert!(ids.is_live(actual.id()));
 let wrong=Ignition::new(key,&actual.car);motion.vehicle_mut(actual.id()).unwrap().car.damage=94.;assert!(commit_ignition(7,&mut host,&mut motion,&mut effects,wrong).is_err());assert_eq!(effects.checks,1);
}
