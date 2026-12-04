//! One authentic helipad/GLB/Scene check; controlled car contact is CPU setup.
use crate::native_physics::{self as physics,Scene,Limits,Cooked,CookLimits,bins,actors::Inputs,PlayerAirCarContact};
use sop_core::{helicopter::{self as air,Chopper,Key},play::Ground};
use sop_world::{AssetSource,MapIndex,streaming::{TileId,Ticket},tile_job::TileBytes};
use std::{sync::Arc,path::PathBuf,future::Future,task::{Context,Poll,Waker}};
struct Files(PathBuf);
impl AssetSource for Files{async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}}
fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("actual immediate disk source")}}
#[cfg_attr(test,test)]
pub(super) fn actual_source_helipad_cast_query_readback_and_car_effect_share_one_scene(){
    let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");let files=Files(root.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());let pad=air::pads::PADS[0];assert_eq!(pad.name,"Zítkovy sady");let point=index.projection().unwrap().to_local(pad.longitude,pad.latitude).unwrap();
    let id=TileId(((point[0]+index.origin[0])/index.tile).floor()as u32,((point[1]+index.origin[1])/index.tile).floor()as u32);assert_eq!(id,TileId(54,57));
    let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());let tile=ready(TileBytes::fetch(&files,&index,id)).unwrap().build_r1(index.clone(),Some(context),None,||false).unwrap();assert!(tile.world.ready(point[0],point[1]));
    let source=tile.physics.as_ref().unwrap().as_ref().unwrap();let cooked=Cooked::prepare(source,CookLimits::default(),||false).unwrap();
    let bytes=std::fs::read(root.join("helicopters.glb")).unwrap();let model=Arc::new(sop_world::models::police_air::PreparedPoliceAir::prepare(&bytes).unwrap());let body=Arc::new(model.body_source(&bytes).unwrap());assert_eq!(body.points().len(),7718);
    let bins=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=std::thread::Builder::new().name("actual-air-Scene-1MiB".into()).stack_size(1024*1024).spawn(move||{let mut scene=Box::new(Scene::new(1,index,bins,Limits{shape_bytes:physics::R2_SHAPE_BYTES,..Default::default()}).unwrap());scene.configure_r2_budget().unwrap();let ticket=Ticket{tile:id,generation:1};scene.expect(1,ticket).unwrap();scene.install(1,ticket,cooked).unwrap();scene.prepare_player_air_body(1,&model,&body).unwrap();let shape=scene.status().shape_reservation_bytes;scene.prepare_player_air_body(1,&model,&body).unwrap();assert_eq!(scene.status().shape_reservation_bytes,shape);(scene,model,body)}).unwrap().join().unwrap();
    let (scene,model,body)=(&mut scene.0,&scene.1,&scene.2);assert!(scene.player_air_body_ready(1,model,body));
    let mut aircraft=Chopper::new(&tile.world,point,0.,f64::INFINITY).unwrap();let key=Key::new(1,1).unwrap();let original=aircraft.snapshot();
    let high=air::BodyPose{point:[point[0],point[1],original.z+10.],..original.body_pose()};let low=air::BodyPose{point:[point[0],point[1],original.z-2.],..original.body_pose()};
    let floor=scene.cast_player_air(1,key,high,low).unwrap().unwrap();assert!(floor.fraction>0.&&floor.fraction<1.&&floor.normal[2]>0.7);
    assert!(scene.cast_player_air(1,Key::new(2,1).unwrap(),high,low).is_err());
    let profile=sop_core::vehicle::profiles().find(|p|p.class==sop_core::vehicle::FourWheelClass::Hatch&&p.variant.is_some()).unwrap();let mut car=sop_core::driving::Car::from_profile(profile,point[0]-3.,point[1],0.).unwrap();car.vx=12.;
    let matrix=glam::DMat4::from_translation(glam::DVec3::new(car.x,tile.world.ground(car.x,car.y),-car.y)).to_cols_array_2d();
    let mut input=Inputs::default();input.push(Scene::player_air_query(key,original,original).unwrap()).unwrap();scene.set_r2_rail_footprints(&input).unwrap();scene.prepare_r2(1,&car,matrix,&input).unwrap();
    let count=scene.r2_status()["sparse_contact_admission"]["aircraft_queries"].as_u64().unwrap();assert_eq!(count,1);assert!(!scene.player_air_readback(1,1,key,original));
    scene.run_r2(1,&mut car,None,&input,Default::default()).unwrap();assert_eq!(scene.steps(),1);assert!(scene.player_air_readback(1,1,key,original));
    let matrix=sop_core::presentation::car_transform(&car,&Default::default(),&tile.world).unwrap().render_matrix_f64().to_cols_array_2d();
    let proof:PlayerAirCarContact=scene.player_air_car_contact(1,key,None,original,&car,matrix).unwrap().expect("actual controlled car closes on aircraft sensor");let duplicate=scene.player_air_car_contact(1,key,None,original,&car,matrix).unwrap().unwrap();let speed=car.vx;let damage=car.damage;let external=car.external_motion.unwrap();let pose=(car.origin,car.axes);
    assert!(proof.closing()>8.);scene.apply_player_air_car_contact(proof,&mut car,false).unwrap();assert!(car.vx.abs()<speed.abs()*0.1);assert!(car.damage>damage);assert_eq!(car.external_motion.unwrap().sequence,external.sequence);assert_eq!((car.origin,car.axes),pose);let now=(car.vx,car.damage);assert_eq!(scene.apply_player_air_car_contact(duplicate,&mut car,false),Err(physics::Error::ForeignSource));assert_eq!((car.vx,car.damage),now);assert_eq!(scene.steps(),1);
    let impacts=scene.take_r2_prop_impacts(1).unwrap();drop(impacts);scene.acknowledge_r2(1).unwrap();assert!(!scene.player_air_readback(1,1,key,original));assert_eq!(scene.steps(),1);
    let request=aircraft.request_after_blasts(100.,physics::DT,None,&tile.world,|a,b|scene.cast_player_air(1,key,a,b).map_err(|_|air::Error::Invalid)).unwrap();assert_eq!(request.before(),original);assert!(request.snapshot().wrecked);assert!(aircraft.commit(request).unwrap());assert!(!aircraft.commit(aircraft.request(physics::DT,None,&tile.world,|_,_|unreachable!()).unwrap()).unwrap());
    eprintln!("actual Source helipad={id:?} point={point:?}, hull=7718points, cast+sensor+finite-car effect+one-step=PASS; Scene1MiB constructor=PASS shape={} records={}",scene.status().shape_reservation_bytes,Scene::r2_record_capacity_bytes(Limits::default()));
}
