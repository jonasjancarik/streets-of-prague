//! Existing Source camera/sky/terrain only. No simulation or independent timer.
use crate::App;
use anyhow::{Context as _,Result};
use sop_core::play::Ground as _;
use sop_render::{CameraUniform,source_scene::{SourceExtent,SourceFramePacket}};
impl App{
 pub(super) fn sun_shadow_packet(&self,packet:SourceFramePacket,extent:SourceExtent)->Result<SourceFramePacket>{
  if let Some(stream)=&self.streaming{stream.clear_sun_shadow_interest();}
  let packet=if !self.graphics_settings.inputs().probe{packet.with_car_probe(sop_render::car_probe::Input::off(u64::from(self.scene_epoch)))}else{packet.hold_car_probe()};
  if !self.options.source_atmosphere{return Ok(packet);}
  let (Some(view),Some(camera),Some(lighting),Some(mvp))=(self.street_lamps.view,self.camera,self.lighting_state,&self.mvp)else{return Ok(packet);};
  let terrain=|x:f64,y:f64|self.streaming.as_ref().and_then(|s|s.cache.residents().filter_map(|r|r.payload.as_ref()).find_map(|p|p.world.lamp_terrain(x,y))).or_else(||mvp.world.lamp_terrain(x,y));
  let Some(centre_terrain)=terrain(view.point[0],view.point[1])else{return Ok(packet);};
  let ground=if self.photo.active(){centre_terrain}else if let Some(stream)=&self.streaming{self.game.active_ground(stream).height(view.point[0],view.point[1])}else{self.game.active_ground(mvp.world.as_ref()).height(view.point[0],view.point[1])};
  anyhow::ensure!(ground.is_finite(),"sun shadow current actual support");
  let mut packet=packet;
  // One paid Auto candidate drains prior probe work before bindings/publication.
  // Retain accepted cubes and the ordinary live world; issue no new capture.
  if self.graphics_settings.inputs().probe&&!self.auto_quality_pending()&&let(Some(stream),Some(gpu))=(&self.streaming,&self.gpu){
   let working=gpu.renderer.car_probe_capture_anchor();stream.set_probe_interest(self.scene_epoch,&mvp.world.index,Some(view.point),working)?;
   // Missing requested content holds accepted cubes and the warmup clock.
   if stream.probe_interest_ready(self.scene_epoch,view.point,working,&gpu.renderer).unwrap_or(false){packet=packet.with_car_probe(sop_render::car_probe::Input::from_source(view.point,ground,u64::from(self.scene_epoch),true)?);}
  }
  // Source retains its overhead screen-up while in street view. Native's
  // established overhead view is north-up; genuine Photo uses its actual up.
  let up=if camera.up[0].hypot(camera.up[2])>0.5{[camera.up[0],camera.up[2]]}else{[0.,-1.]};
  let len=up[0].hypot(up[1]);let [ux,uz]=up.map(|n|n/len);let aspect=extent.aspect64();let tan=(camera.fov.to_radians()*0.5).tan();let (hx,hz)=(view.height*tan*aspect,view.height*tan);
  let mut samples=[0.;9];let mut k=0;for x in [-1.,0.,1.]{for z in [-1.,0.,1.]{let px=view.point[0]+x*hx*-uz+z*hz*ux;let pz= -view.point[1]+x*hx*ux+z*hz*uz;let Some(h)=terrain(px,-pz)else{if let Some(stream)=&self.streaming{stream.set_sun_shadow_interest(self.scene_epoch,&mvp.world.index,sop_render::sun_shadows::Interest::receiver(view.point,view.height,camera.fov,aspect,up))?;}return Ok(packet);};samples[k]=h-ground;k+=1;}}
  let mut input=sop_render::sun_shadows::Input::from_source(CameraUniform::new(camera,aspect as f32),[view.point[0],ground,-view.point[1]],view.height,camera.fov,aspect,up,lighting.offset,samples,self.launched.elapsed().as_secs_f64()*1000.,u64::from(self.scene_epoch)).context("actual Source directional shadow fit")?;
  if let Some(stream)=&self.streaming{stream.set_sun_shadow_interest(self.scene_epoch,&mvp.world.index,input.interest)?;input.coverage_ready=stream.sun_shadow_status(self.scene_epoch).coverage_ready;}
  packet.with_people_shadows(self.graphics_settings.inputs().people_simple).with_sun_shadows(input)
 }
}
