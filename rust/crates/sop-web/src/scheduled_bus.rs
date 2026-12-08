//! Scheduled Source bus passengers. Traffic owns every Run/Car/lease and the
//! sole R2 Scene; these adapters own readiness, tickets and shared presentation.
pub(crate) mod assets;
mod passenger;
mod driving;
use anyhow::{Context,Result,ensure};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu,TemporaryGpu},tile_job::PreparedTile};
use std::{mem::size_of,sync::Arc};
pub(crate) struct Prepared{pub models:Arc<sop_world::models::bus_service::PreparedBuses>,pub service:Arc<sop_world::bus_service::Prepared>,_models:Arc<crate::van::BusFamily>}
impl Prepared{pub fn has_credit(&self)->bool{Arc::ptr_eq(&self.models,&self._models.shared_models())&&self._models.retained_bytes()>=self.models.retained_bytes()+sop_render::bus_service::PICTURE_CPU_BYTES+size_of::<crate::van::BusFamily>()+size_of::<Self>()+4*size_of::<usize>()}pub fn retained_bytes(&self)->Result<usize>{Ok(size_of::<Self>()+self.service.retained_bytes()? )}}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]pub(crate) enum Purpose{Service,Bank,Caption,Image,Picture}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]pub(crate) struct Key{pub epoch:u64,pub serial:u64,pub purpose:Purpose}
pub(crate) struct PictureCredit{pub cpu:TemporaryCpu,pub gpu:TemporaryGpu}
pub(crate) enum Work{
 Service(assets::ServiceWork),Bank{service:Arc<sop_world::bus_service::Prepared>},
 Caption(crate::native_bus_captions::Work),Image(crate::native_stop_bank::Work),
 Picture{request:Box<sop_render::stop_signs::StopSignsRequest>,upload:crate::source::ActorUpload,retained:PictureCredit},
}
pub(crate) enum Finished{
 Service(assets::ServicePayload),Bank(assets::BankPayload),
 Caption(crate::native_bus_captions::Completed),Image(crate::native_stop_bank::Completed),
 Picture{ready:Box<sop_render::stop_signs::ReadyStopSigns>,upload:crate::source::ActorUpload,retained:PictureCredit},
}
impl Work{
 pub async fn run(self,data:&crate::browser::FetchAssets,signal:Option<&wasm_bindgen::JsValue>,index:&Arc<MapIndex>,available:usize,cancel:&impl Fn()->bool)->Result<Finished>{
  match self{
   Self::Service(work)=>Ok(Finished::Service(work.run(data,signal,index,cancel).await?)),
   Self::Bank{service}=>Ok(Finished::Bank(assets::BankPayload::prepare(&service,signal,available,cancel).await?)),
   Self::Caption(work)=>{if cancel(){work.cancel_flag().store(true,std::sync::atomic::Ordering::Release);}Ok(Finished::Caption(work.run()))},
   Self::Image(work)=>{let response=if cancel(){Err(anyhow::anyhow!("Source stop image cancelled"))}else{match work.range(){Ok((_,offset,bytes,total))=>crate::browser::FetchAssets("/rust-stop-bank".into()).read_range("stop-images-v2.bin",offset,bytes,total,signal).await,Err(error)=>Err(error)}};Ok(Finished::Image(work.complete_range(response)))},
   Self::Picture{request,upload,retained}=>{let ready=(*request).run().await?;let upload=upload.retained_stops(&ready)?;Ok(Finished::Picture{ready:Box::new(ready),upload,retained})},
  }
 }
}
pub(crate) struct Bank{
 pub payload:assets::BankPayload,pub cpu:Arc<TemporaryCpu>,
 pub picture:Option<PictureCredit>,
}
pub(crate) struct State{
 pub owner:crate::native_buses::State,
 pub stops:crate::native_departures::Prepared,
 pub placement:crate::native_stop_placement::Placement,
 pub signs:Option<crate::native_stop_bank::Runtime>,
 pub pid:sop_core::money::PidRide,pub permit:Option<crate::native_police::inspector::NoTicketPermit>,
 pub ride_at:Option<bool>,pub ticket_was:bool,pub wait_scale:f64,
 pub rows:[String;12],pub landing_wait:Option<[f64;2]>,pub waiting_send:bool,
 pub follow:crate::native_follow::NativeFollow,
 pub waiting:crate::native_stop_waiting::State,
 _memory:sop_core::network::GraphMemory,_stops:TemporaryCpu,
}
impl State{
 pub fn private_cpu_bytes(&self)->usize{self._stops.bytes()+self.owner.picture_cache_cpu_bytes()+self.signs.as_ref().map_or(0,|s|s.image_credit_bytes())}
 pub fn publish(payload:assets::ServicePayload,cache:&Cache<PreparedTile>,graph:&sop_core::network::DriveGraph,epoch:u64,pool:Option<crate::native_bus_captions::Pool>)->Result<Box<Self>>{
  let assets::ServicePayload{prepared,stops,memory}=payload;
  ensure!(prepared._models.owns_cache(cache)&&prepared.service.cache_owned_by(cache)&&prepared.service.owns(&prepared.service.index,graph),"bus publication actual same Cache/map/Graph");
  let row_credit=cache.reserve_temporary_cpu(crate::native_buses::State::picture_bytes()).context("scheduled bus complete render rows/current candidate")?;
  let headers=graph.budget().reserve_memory(size_of::<Self>()+12*256+crate::native_stop_placement::Placement::preparation_bytes())?;
  let pool=match pool{Some(pool)=>pool,None=>crate::native_bus_captions::Pool::with_budget(&prepared.models,graph.budget())?};

  let waiting=crate::native_stop_waiting::State::new_buses(epoch.try_into()?,graph.budget(),&stops,&prepared.service.routes)?;
  let owner=crate::native_buses::State::new_with_shared_pool(prepared,epoch.try_into()?,graph,cache,row_credit,pool)?;
  let follow=crate::native_follow::NativeFollow::new(epoch).map_err(|e|anyhow::anyhow!("same scheduled Bus camera scope: {e:?}"))?;
  Ok(Box::new(Self{owner,stops:crate::native_departures::Prepared{stops},placement:Default::default(),signs:None,pid:Default::default(),permit:None,ride_at:None,ticket_was:false,wait_scale:1.,rows:std::array::from_fn(|_|String::with_capacity(256)),landing_wait:None,waiting_send:false,follow,waiting,_memory:headers,_stops:memory}))
 }
 #[allow(clippy::too_many_arguments,reason="Exact initial Source frame, same borrowed graph/support/renderer and retained RNG" )]
 pub fn initial(&mut self,traffic:&mut crate::native_traffic::NativeTraffic,nav:&mut crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,world:&impl sop_core::play::Ground,r:&sop_render::Renderer,at:[f64;2],camera:sop_core::Camera,radius:f64,random:&mut dyn FnMut()->f64)->Result<bool>{
  self.owner.prepare_navigation(traffic,nav,coverage,0.)?;
  let edges=nav.candidates(coverage,at)?;
  if !self.owner.selection_ready(nav,coverage,&edges.values)?{return Ok(false);}
  while self.owner.initial_left>0{
   if self.owner.spawn_point().is_none(){
    if !r.buses_ready(&self.owner.assets.models){self.owner.hold=Some("actual_bus_renderer_preparing");return Ok(false);}
    ensure!(self.owner.pool.spare()>0,"actual current/candidate scheduled caption union");
    let mut avoid=|x:f64,y:f64|(x-camera.eye[0]).hypot(y+camera.eye[2])>radius&&(!world.ready(x,y)||world.base_cell(x,y)!=255);
    if !self.owner.select_random(traffic.core_traffic(),&nav.drive,&edges.values,random,&mut avoid,crate::native_buses::Origin::Initial)?{self.owner.initial_left-=1;continue;}
   }
   if self.owner.publish_pending(traffic,nav,coverage,world,r,random)?.is_none(){return Ok(false);}
  }Ok(true)
 }
 pub fn regions(&self)->impl Iterator<Item=Result<[[f64;2];2]>>+'_ {
  self.owner.pending_region().into_iter().chain(self.landing_wait.map(|p|[[p[0]-60.,p[1]-60.],[p[0]+60.,p[1]+60.]])).map(Ok)
 }
 pub fn active(&self)->bool{self.owner.active()}
 pub fn attach_bank(&mut self,bank:&Bank){self.signs=Some(crate::native_stop_bank::Runtime::new(bank.payload.bank.clone(),"/rust-stop-bank/stop-images-v2.bin".into(),bank.cpu.clone(),Default::default()));}
 pub fn status(&self,traffic:&crate::native_traffic::NativeTraffic)->serde_json::Value{
  let o=&self.owner;
  serde_json::json!({"stop_waiting":self.waiting.status(),"epoch":o.epoch,"catalogue_retained_bound":o.assets.retained_bytes().ok(),"placement":self.placement.status(),"initial_left":o.initial_left,"hold":o.hold,"active":o.active(),"vehicle":o.ride.vehicle,"destination":o.ride.destination,"scale":o.ride.scale,"waiting":o.ride.waiting,"held":o.ride.held,"off":o.ride.off,"boardings":o.boardings,"alightings":o.alightings,"last_landing":o.last_landing,"captions":o.pool.status(),"pid":self.pid.state.map(|p|format!("{p:?}")),"grace":self.pid.left,"landing_wait":self.landing_wait,"stop":o.board.selected.and_then(|i|self.stops.stops.stops.get(i).map(|s|serde_json::json!({"index":i,"name":s.name,"point":[s.x,s.y],"placed":s.placed}))),"due":o.board.due.iter().map(|d|serde_json::json!({"id":d.id,"route":d.route,"eta":d.eta,"here":d.here,"mine":d.mine})).collect::<Vec<_>>(),"actors":traffic.core_traffic().agents().iter().filter_map(|a|a.bus().map(|r|{let route=a.route();let lane=route.legs()[0].path().at(route.station());let mut row=serde_json::json!({"id":a.vehicle().id(),"route":o.route_of(a.vehicle().id()),"stop":r.stop,"along":r.along,"dwell":r.dwell,"lost":r.lost,"reference":r.line.reference,"kind":a.vehicle().car.body_key(),"x":a.vehicle().car.x,"y":a.vehicle().car.y,"h":a.vehicle().car.h,"hired":a.hired(),"external_motion":a.vehicle().car.external_motion,"point":[a.vehicle().car.x,a.vehicle().car.y],"speed":a.vehicle().car.speed()});row["agent_state"]=serde_json::json!(a.source_state());row["motion_intent"]=serde_json::json!(a.motion_intent());row["lane"]=serde_json::json!({"head":route.head().raw().id,"edge":route.legs()[0].edge().map(|e|e.raw().id.as_str()),"turn":route.legs()[0].turn(),"station":route.station(),"sample":[lane.x,lane.y,lane.ang],"offset":route.head().lane_offset(),"width":route.head().raw().width});row})).collect::<Vec<_>>(),"stops":self.signs.as_ref().map(|s|s.status())})
 }
}
