//! Source ordinary E / Police.take over the same finite body and City lease.
use crate::*;
impl App {
 pub(crate) fn police_key(&mut self,key:KeyCode)->bool{
  if key!=KeyCode::KeyX||self.game.car.burnt==Some(true)||!self.game.driving||self.player_vehicle.city_id().is_none()||!sop_core::traffic::CityVehicle::supported_police_body(&self.game.car){return false}
  #[cfg(feature="rapier-physics")]
  if self.r2_prefix.is_some(){return true}
  if self.city_continuation.is_some()||self.game.paused||self.game.boarding.active(){return true}
  use sop_core::driving::Beacon;self.game.car.beacon=Some(match self.game.car.beacon.unwrap_or(Beacon::Lights){Beacon::Lights=>Beacon::Siren,Beacon::Siren=>Beacon::Off,Beacon::Off=>Beacon::Lights});true
 }
 pub(crate) fn police_interact(&mut self)->Result<bool>{self.police_interact_choice(None)}
 pub(crate) fn prepare_police_take(&mut self)->Result<bool>{
  let Some(pending)=self.police.pending_take.as_ref()else{return Ok(true)};let q=&pending.choice;
  if q.epoch!=u64::from(self.scene_epoch)||q.walker!=[self.game.walker.x,self.game.walker.y,self.game.walker.h]||self.game.driving||self.game.boarding.active(){self.police.cancel_take();return Ok(true);}
  let id=q.id;let car=q.car;
  let actual=self.police.owner.as_ref().and_then(|p|p.vehicle(id)).or_else(||self.city_traffic.as_ref().and_then(|t|t.vehicle(id))).or_else(||self.city_motion.as_ref().and_then(|m|m.0.vehicle(id)));
  if actual.is_none_or(|v|[v.car.x,v.car.y,v.car.h]!=car){self.police.cancel_take();return Ok(true);}
  self.police_interact_choice(Some(id))?;Ok(self.police.pending_take.is_none())
 }
 fn police_interact_choice(&mut self,chosen:Option<sop_core::city_identity::CityActorId>)->Result<bool>{
  if !self.options.police||self.game.paused||self.game.driving||self.game.boarding.active()||self.game.walker.flight.is_some()||self.player_vehicle.city_id().is_some(){return Ok(false)}
  let (Some(police),Some(stream),Some(mvp),Some(gpu),Some(traffic),Some((motion,_)),Some(crowd),Some(camera),Some(window))=(&mut self.police.owner,&self.streaming,&self.mvp,&self.gpu,&mut self.city_traffic,&mut self.city_motion,&self.city_crowd,self.camera,&self.window)else{return Ok(false)};
  let world=GroundView::new(&mvp.world,Some(stream));let at=[self.game.walker.x,self.game.walker.y];let foot=&self.game.walker_support;let mut best=f64::INFINITY;let mut selected=None;
  let mut inspect=|id:Option<sop_core::city_identity::CityActorId>,car:&sop_core::driving::Car,support:&sop_core::support::Support|->Result<()>{
   if car.burnt==Some(true)||car.overturned(){return Ok(())}let gap=car.interaction_vehicle().gap(at);if gap>1.8||gap>=best{return Ok(())}
   anyhow::ensure!(world.ready(car.x,car.y),"ordinary Police selection support preparing");if sop_core::driving::body_contact::apart(foot.height,support.height){return Ok(())}best=gap;selected=id.filter(|_|sop_core::traffic::CityVehicle::supported_police_body(car));Ok(())
  };
  if self.player_vehicle.original_present(){inspect(None,&self.game.car,&self.game.car_support)?;}
  for v in motion.loose(){let v=v.vehicle();inspect(Some(v.id()),&v.car,&v.support)?;}
  for a in traffic.agents(){let v=a.vehicle();inspect(Some(v.id()),&v.car,&v.support)?;}
  for c in police.cars(){inspect(Some(c.vehicle.id()),&c.vehicle.car,&c.vehicle.support)?;}
  if let Some(owner)=&self.medical.owner{for r in owner.rigs(){inspect(Some(r.vehicle.id()),&r.vehicle.car,&r.vehicle.support)?;}}
  if let Some(owner)=&self.fire.owner{for r in owner.rigs(){inspect(Some(r.vehicle.id()),&r.vehicle.car,&r.vehicle.support)?;}}
  let Some(id)=selected else{if chosen.is_some(){self.police.cancel_take();}return Ok(false)};
  if chosen.is_some_and(|p|p!=id){self.police.cancel_take();return Ok(false)}
  #[cfg(feature="rapier-physics")]
  if self.r2_prefix.is_some(){return Ok(true)}
  if self.carried_bag.carried().is_none()&&self.cycle_contacts.as_ref().is_some_and(|c|c.bags().iter().any(|b|(b.x-at[0]).hypot(b.y-at[1])<2.&&(b.x-at[0]).hypot(b.y-at[1])<=best)){return Ok(false)}
  anyhow::ensure!(self.options.rapier_r2&&gpu.renderer.police_cars_ready(&police.assets().bodies),"actual Police finite body/cabin preparing");
  if self.player_vehicle.original_present()&&self.player_vehicle.retained_transform(native_motion::Key::Foreground).is_none(){self.player_vehicle.prepare_original(&mut self.game,&world).map_err(|e|anyhow::anyhow!("Police Original: {e:?}"))?;}
  let vehicle=police.vehicle(id).or_else(||traffic.vehicle(id)).or_else(||motion.vehicle(id)).context("actual selected Police owner")?;
  anyhow::ensure!(vehicle.police_body_key().is_some(),"actual Police livery/RAM bank");
  self.player_vehicle.preflight_police_entry(&self.game,vehicle,&world,sop_core::crowd::Look::SOURCE_SELF).map_err(|e|anyhow::anyhow!("ordinary Police door: {e:?}"))?;
  anyhow::ensure!(vehicle.car.physical.is_none()&&vehicle.car.external_motion.is_some_and(|m|m.wheel_count==4&&m.valid_wheels()),"actual Police finite body preparing");
  #[cfg(feature="rapier-physics")]
  anyhow::ensure!(self.physics.r2_acknowledged(u64::from(self.scene_epoch))?&&self.physics.r2_ridden_ids().any(|key|key==id)&&vehicle.car.external_motion.is_some_and(|m|m.owner==u64::from(self.scene_epoch)&&self.physics.r2_next_sequence().is_ok_and(|next|m.sequence.checked_add(1)==Some(next))),"actual Police same-epoch acknowledged body/readback preparing");
  let size=window.inner_size();let radius=self.overhead_zoom.offscreen_radius(camera.fov,f64::from(size.width.max(1))/f64::from(size.height.max(1)))?;
  let env=native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,camera,radius,nearby:self.police.nearby.as_ref(),tracks:self.police.tracks.as_ref()};
  if police.full_source()&&let Some(p)=police.player_take_support(vehicle,&world)?{
   if self.police.pending_take.is_none(){self.police.pending_take=Some(native_police_main::PendingTake::new(stream.navigation.drive.budget(),native_police::TakeChoice::new(u64::from(self.scene_epoch),vehicle,&self.game))?);}
   self.police.take_support=Some([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]);return Ok(true);
  }
  police.preflight_player_take(vehicle,&env)?;
  // Reserve the existing return destination before crew, crime, or timed GetIn.
  let mut transfer=if motion.vehicle(id).is_some(){motion.take_for_control(id).map_err(|e|anyhow::anyhow!("Police loose transfer: {e:?}"))?}else{
   let reservation=motion.reserve_city_control_slot(id).map_err(|e|anyhow::anyhow!("Police return destination: {e:?}"))?;
   let vehicle=if let Some(v)=police.take_player_chase(id,traffic,&env)?{v}else{traffic.take_for_shunt(id).context("actual Police Traffic transfer")?};reservation.attach(vehicle)
  };
  let first=match police.finish_player_take(transfer.vehicle_mut(),traffic,&env){Ok(v)=>v,Err(error)=>{let rejected=native_player_vehicle::RejectedControl{error:native_player_vehicle::Error::Unready,transfer};self.player_vehicle.retain_bus_refusal(rejected);return Err(error.into())}};
  if first&&let Err(error)=police.crime(sop_core::police::Crime::StealCop,[transfer.vehicle().car.x,transfer.vehicle().car.y],None,&env,traffic,motion,crowd,&stream.navigation,&stream.coverage,self.lighting_state.map_or(0.,|s|s.dark),&mut||self.random.draw()){
   self.player_vehicle.retain_bus_refusal(native_player_vehicle::RejectedControl{error:native_player_vehicle::Error::Unready,transfer});return Err(error.into());
  }
  if let Err(rejected)=self.player_vehicle.enter_police(&mut self.game,transfer,motion,&world,sop_core::crowd::Look::SOURCE_SELF){let error=self.player_vehicle.retain_bus_refusal(rejected);anyhow::bail!("preflighted Police.take entry changed; actual owner retained: {error:?}");}
  self.police.cancel_take();
  self.controlled_appearance=Some(presentation::ControlledAppearance::from_owner(&self.game,&self.player_vehicle)?);self.foreground_bodies=None;Ok(true)
 }
}
