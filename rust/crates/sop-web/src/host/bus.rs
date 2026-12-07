//! Browser input/real-frame ports; shared Native owners keep every Bus rule.
use super::*;
impl WebGame{
 fn bus_takeover_action(&mut self)->Result<bool>{
  if self.game.paused||self.metro_active()||self.graphics_lost(){return Ok(false);}
  if !self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.ready()&&!c.held&&c.buses.as_ref().is_some_and(|b|b.active())){return Ok(false);}
  let scope=self.bus_scope()?;
  let source=self.source.as_mut().unwrap();
  if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(false);}
  let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
  let changed=source.traffic.as_mut().unwrap().bus_takeover(source.physics.as_mut().context("F same Scene")?,&self.mvp,self.traffic_assets.as_ref().context("F actual figures")?,self.van.as_ref().context("F actual road bank")?,&mut self.game,&ground,&self.gpu.as_ref().context("F actual Renderer")?.renderer,&mut self.session.progress,&mut self.session.random,scope)?;
  if changed{self.eye.reset();self.cockpit.reset();self.last_camera=None;self.jump_pending=false;self.accumulator=0.;self.frame_control.discard();}
  Ok(changed)
 }
 fn bus_scope(&mut self)->Result<crate::traffic::Scope>{
  let source=self.source.as_ref().context("Bus actual Source")?;
  let city=source.traffic.as_ref().context("Bus actual City")?;
  let camera=match self.last_camera{Some(camera)=>camera,None=>self.game.camera(&crate::source::View::new(Some(source),&self.mvp),0.)};
  let gpu=self.gpu.as_ref().context("Bus actual renderer")?;
  let radius=self.overhead_zoom.offscreen_radius(camera.fov,gpu.config.width as f64/gpu.config.height.max(1)as f64)?;
  let season=sop_core::season::Season::at(self.session.progress.season_day).context("Bus actual season")?;
  Ok(crate::traffic::Scope{epoch:city.epoch,clock:self.session.progress.clock.t,camera,radius,wardrobe:sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]},foot_before:[self.game.walker.x,self.game.walker.y],dim:Self::source_input(&self.session,&self.game).sky(camera)?.lighting.dark,guns:self.settings.as_ref().map_or(Default::default(),|s|s.gun_difficulty())})
 }
 pub(super) fn try_bus_interact(&mut self)->Result<Option<bool>>{
  if !self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.ready()&&c.buses.is_some())||self.game.paused{return Ok(None);}
  let scope=self.bus_scope()?;
  let source=self.source.as_mut().unwrap();
  if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(None);}
  let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
  let city=source.traffic.as_mut().unwrap();
  let physics=source.physics.as_mut().context("Bus same Scene")?;
  let changed=city.bus_interact(physics,&self.mvp,self.traffic_assets.as_ref().context("Bus actual figures")?,&mut self.game,&ground,&self.gpu.as_ref().context("Bus actual renderer")?.renderer,&mut self.session.progress,&mut self.session.random,scope)?;
  if changed==Some(true){self.eye.reset();self.cockpit.reset();self.last_camera=None;self.jump_pending=false;self.accumulator=0.;self.frame_control.discard();}
  Ok(changed)
 }
 /// Board/watch/scale happen once per real frame, not once per accelerated step.
 pub(super) fn bus_begin_frame(&mut self,real_dt:f64,throttle:f64,handbrake:bool,run:bool)->Result<Option<f64>>{
  if !self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.ready()&&c.buses.is_some())||self.metro_active(){return Ok(None);}
  if self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.held){return Ok(Some(1.));}
  let scope=self.bus_scope()?;
  let source=self.source.as_mut().unwrap();
  if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(Some(0.));}
  let physics=source.physics.as_mut().context("Bus same Scene")?;
  if !physics.credit_ready(){return Ok(Some(0.));}
  let city=source.traffic.as_mut().unwrap();
  let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
  let dt=if self.game.paused{0.}else{real_dt};
  // Same real-frame prelude, resumed at its actual hold: watch once, alight
  // until supported, placement/Board once, then metadata/selection retry.
  // No extra real dt or PID update is consumed while the Source job works.
  let was_active=city.buses.as_ref().unwrap().active();
  let bus=city.buses.as_mut().unwrap();
  let leave=if was_active{
   let lost=bus.owner.ride.lost(city.runtime.traffic.core_traffic())?;
   if !lost&&self.frame_control.bus_stage()==0{bus.owner.ride.watch(city.runtime.traffic.core_traffic(),dt)?;}
   lost||(!city.wanted.police().and_then(|p|p.inspector.as_deref()).is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide)&&bus.owner.ride.arrived(city.runtime.traffic.core_traffic())?)||bus.landing_wait.is_some()
  }else{false};
  self.frame_control.bus_stage_done(self.frame_control.bus_stage().max(1));
  if self.frame_control.bus_stage()==1&&!self.game.paused&&leave{
   if !city.bus_alight(physics,&self.mvp,self.traffic_assets.as_ref().context("Bus actual figures")?,&mut self.game,&ground,&mut self.session.progress,&mut self.session.random,scope)?{return Ok(Some(0.));}
   self.eye.reset();self.cockpit.reset();self.last_camera=None;
  }
  self.frame_control.bus_stage_done(self.frame_control.bus_stage().max(2));
  let bus=city.buses.as_mut().unwrap();
  if self.frame_control.bus_stage()==2{
  bus.placement.update_with(dt,[self.game.walker.x,self.game.walker.y],&mut bus.stops,&city.roads,&source.coverage,&ground)?;
  let eligible=!was_active&&!self.game.driving&&!self.game.boarding.active()&&!bus.active()&&self.game.walker.flight.is_none()&&self.game.walker_support.level!=Some(sop_core::support::ROOFTOP);
  bus.waiting_send|=bus.owner.update_board(dt,[self.game.walker.x,self.game.walker.y],eligible,&bus.stops.stops,&city.runtime.traffic)?;
  self.frame_control.bus_stage_done(3);
  }
  if bus.waiting_send&&bus.owner.can_select(&self.gpu.as_ref().unwrap().renderer){
   let edges=city.roads.candidates(&source.coverage,[self.game.walker.x,self.game.walker.y])?;
   if !bus.owner.selection_ready(&city.roads,&source.coverage,&edges.values)?{return Ok(Some(0.));}
   crate::native_bus_passenger::waiting_start(&mut bus.owner,&city.runtime.traffic,&city.roads.drive,&edges.values,&ground,scope.camera,scope.radius,&mut||self.session.random.draw())?;
   bus.waiting_send=false;
  }
  if bus.owner.pending_origin().is_some_and(|o|o!=crate::native_buses::Origin::Refill){bus.owner.publish_pending(&mut city.runtime.traffic,&city.roads,&source.coverage,&ground,&self.gpu.as_ref().unwrap().renderer,&mut||self.session.random.draw())?;}
  let scale=crate::native_bus_passenger::scale(&mut bus.owner,&city.runtime.traffic,&source.coverage,&ground,dt,false,handbrake,throttle,run,&mut bus.wait_scale,&mut bus.pid)?;
  sop_core::trams::WorldSteps::new(real_dt,scale,self.game.paused)?;
  Ok((bus.active()||bus.owner.board.selected.is_some()).then_some(scale))
 }
 pub(super) fn finish_bus_frame(&mut self)->Result<()>{
  let Some(city)=self.source.as_mut().and_then(|s|s.traffic.as_mut()).filter(|c|!c.held)else{return Ok(());};
  let Some(bus)=city.buses.as_mut().filter(|b|b.active())else{return Ok(());};
  let inspector=city.wanted.police_mut().and_then(|p|p.inspector.as_deref_mut());
  crate::native_bus_passenger::finish(&mut bus.owner,&mut city.runtime.traffic,&mut bus.pid,bus.permit.as_ref(),inspector,&mut bus.ticket_was,&mut bus.ride_at,&mut self.session.progress,city.epoch,[self.game.walker.x,self.game.walker.y],&mut||self.session.random.draw())
 }
}
#[wasm_bindgen]
impl WebGame{
 pub fn bus_state(&mut self)->Result<String,JsValue>{self.bus_json(false).map_err(js_error)}
 pub fn bus_status(&mut self)->Result<String,JsValue>{self.bus_json(true).map_err(js_error)}
 pub fn bus_input(&mut self,key:&str,repeat:bool)->Result<bool,JsValue>{self.bus_action(key,repeat).map_err(js_error)}
}
impl WebGame{
 fn bus_json(&mut self,detailed:bool)->Result<String>{
  let driven=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).and_then(|o|o.player.city_id()).filter(|_|self.game.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car));
  let lang=self.settings.as_ref().map_or(sop_app::persistence::preferences::Lang::En,|s|s.language());
  let Some(city)=self.source.as_mut().and_then(|s|s.traffic.as_mut())else{return Ok("{\"active\":false,\"rows\":[]}".into())};
  let Some(bus)=city.buses.as_mut()else{return Ok("{\"active\":false,\"rows\":[]}".into())};
  // Ordinary HUD copies only its bounded12 rows, not the full actor bank.
  let state=detailed.then(||bus.status(&city.runtime.traffic));
  let active=bus.active();let can_leave=active&&bus.owner.ride.can_leave(city.runtime.traffic.core_traffic())?;
  let boardable=self.gpu.as_ref().map(|g|bus.owner.boardable(&self.game,&city.runtime.traffic,&g.renderer)).transpose()?.flatten();
  let rows=crate::native_bus_hud::rows(&bus.owner,&city.runtime.traffic,lang,self.session.progress.wallet.balance,driven.map(|id|(id,self.game.car.speed(),bus.waiting.driven_doors_open(id))),&bus.pid,&mut bus.rows);
  Ok(serde_json::to_string(&serde_json::json!({"active":active,"driven":driven,"can_leave":can_leave,"boardable":boardable,"rows":rows,"runtime":state}))?)
 }
}
impl WebGame{
 fn bus_action(&mut self,key:&str,repeat:bool)->Result<bool>{
  if key=="confirm"{return if repeat{Ok(true)}else{Ok(self.interact())};}
  if key=="takeover"{return if repeat{Ok(true)}else{self.bus_takeover_action()};}
  if self.game.paused||self.metro_active()||self.graphics_lost(){return Ok(false);}
  let Some(source)=self.source.as_mut()else{return Ok(false);};
  if source.arrival.is_some()||source.arrival_request.is_some(){return Ok(false);}
  let Some(city)=source.traffic.as_mut().filter(|c|c.ready()&&!c.held)else{return Ok(false);};
  if !source.physics.as_ref().is_some_and(|p|p.credit_ready()&&!p.scene.r2_pending_contacts()){return Ok(false);}
  if key=="doors"{
   let Some(bus)=city.buses.as_mut()else{return Ok(false);};
   let Some(id)=source.physics.as_ref().and_then(|p|p.owner.as_ref()).and_then(|o|o.player.city_id()).filter(|_|self.game.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car))else{return Ok(false);};
   if !repeat{bus.waiting.toggle_driven_doors(id,&mut self.game.car);}return Ok(true);
  }
  let Some(bus)=city.buses.as_mut().filter(|b|b.active())else{return Ok(false);};
  if repeat&&key!="up"&&key!="down"{return Ok(true);}
  match key{
   "up"=>bus.owner.ride.pick(city.runtime.traffic.core_traffic(),-1)?,
   "down"=>bus.owner.ride.pick(city.runtime.traffic.core_traffic(),1)?,
   "ticket1"|"ticket2"|"ticket3"|"ticket4"=>{
    if city.wanted.police().and_then(|p|p.inspector.as_deref()).is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide){return Ok(true);}
    let index=match key{"ticket1"=>0,"ticket3"=>2,"ticket4"=>3,_=>1};
    crate::native_bus_passenger::buy_ticket(&mut bus.pid,&mut self.session.progress,index)?;
   },
   _=>return Ok(false),
  }Ok(true)
 }
}
