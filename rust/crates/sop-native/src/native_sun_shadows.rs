//! Existing Source camera/sky/terrain only. No simulation or independent timer.
use crate::App;
use anyhow::{Context as _,Result};
use sop_render::{CameraUniform,source_scene::SourceFramePacket};

/// Fit once, before FigureKit selection. The packet consumes that same light
/// camera even when the previous population picture is held during streaming.
#[derive(Default)]
pub(super) struct Frame {
    sun: Option<sop_render::sun_shadows::Input>,
    probe: Option<sop_render::car_probe::Input>,
    simple: bool,
}
impl Frame {
    pub(super) fn visibility(&self, gpu: &crate::Gpu, camera: sop_core::Camera)
        -> Result<Option<sop_render::simple_people::Visibility>> {
        Ok(gpu.renderer.simple_people_visibility(camera, gpu.render_extent()?.aspect(), self.sun.as_ref()))
    }

    pub(super) fn apply(self, packet: SourceFramePacket) -> Result<SourceFramePacket> {
        let packet = match self.probe {
            Some(p) => packet.with_car_probe(p),
            None => packet.hold_car_probe(),
        };
        match self.sun {
            Some(sun) => packet.with_people_shadows(self.simple).with_sun_shadows(sun),
            None => Ok(packet),
        }
    }
}
impl App{
 pub(super) fn sun_shadow_frame(&self)->Result<Frame>{
  let Some(gpu)=self.gpu.as_ref().filter(|g|g.renderer.source_scene().is_some())else{return Ok(Frame::default());};
  let extent=gpu.render_extent()?;
  if let Some(stream)=&self.streaming{stream.clear_sun_shadow_interest();}
  let mut packet=Frame{
      sun:None,
      simple:self.graphics_settings.inputs().people_simple,
      probe:(!self.graphics_settings.inputs().probe).then(||sop_render::car_probe::Input::off(u64::from(self.scene_epoch))),
  };
  if !self.options.source_atmosphere{return Ok(packet);}
  let (Some(view),Some(camera),Some(lighting),Some(mvp))=(self.street_lamps.view,self.camera,self.lighting_state,&self.mvp)else{return Ok(packet);};
  let terrain=|x:f64,y:f64|self.streaming.as_ref().and_then(|s|s.cache.residents().filter_map(|r|r.payload.as_ref()).find_map(|p|p.world.lamp_terrain(x,y))).or_else(||mvp.world.lamp_terrain(x,y));
  if terrain(view.point[0],view.point[1]).is_none(){return Ok(packet);}
  let Some(ground)=self.camera_ground_height(camera)else{return Ok(packet);};
  // One paid Auto candidate drains prior probe work before bindings/publication.
  // Keep the current-frame donor interest live, but issue no new capture.
  if self.graphics_settings.inputs().probe&&let(Some(stream),Some(gpu))=(&self.streaming,&self.gpu){
   let working=gpu.renderer.car_probe_capture_anchor();stream.set_probe_interest(self.scene_epoch,&mvp.world.index,Some(view.point),working)?;
   // Missing requested content holds accepted cubes and the warmup clock.
   if !self.auto_quality_pending()&&stream.probe_interest_ready(self.scene_epoch,view.point,working,&gpu.renderer).unwrap_or(false){
       let mut input = sop_render::car_probe::Input::from_source(view.point,ground,u64::from(self.scene_epoch),true)?;
       if self.local_light.local_reflections && !self.photo.active()
           && self.game.view != sop_core::play::View::Overhead
       {
           let facades = stream.cache.residents().filter_map(|r| {
               let shell = r.payload.as_ref()?.shell.as_ref().ok()?.as_ref()?;
               Some(shell.close.as_ref().ok()?.as_ref())
           });
           input = input.with_street(gpu.renderer.car_probe_starts_cube(), facades);
       }
       packet.probe = Some(input);
   }
  }
  // fitShadow uses the retained overhead orientation in street views too.
  let up=if self.photo.active() && camera.up[0].hypot(camera.up[2])>0.5 {
      [camera.up[0],camera.up[2]]
  } else {self.compass.screen_up()};
  let len=up[0].hypot(up[1]);let [ux,uz]=up.map(|n|n/len);let aspect=extent.aspect64();let tan=(camera.fov.to_radians()*0.5).tan();let (hx,hz)=(view.height*tan*aspect,view.height*tan);
  let mut samples=[0.;9];let mut k=0;for x in [-1.,0.,1.]{for z in [-1.,0.,1.]{let px=view.point[0]+x*hx*-uz+z*hz*ux;let pz= -view.point[1]+x*hx*ux+z*hz*uz;let Some(h)=terrain(px,-pz)else{if let Some(stream)=&self.streaming{stream.set_sun_shadow_interest(self.scene_epoch,&mvp.world.index,sop_render::sun_shadows::Interest::receiver(view.point,view.height,camera.fov,aspect,up))?;}return Ok(packet);};samples[k]=h-ground;k+=1;}}
  let mut input=sop_render::sun_shadows::Input::from_source(CameraUniform::new(camera,aspect as f32),[view.point[0],ground,-view.point[1]],view.height,camera.fov,aspect,up,lighting.offset,samples,self.launched.elapsed().as_secs_f64()*1000.,u64::from(self.scene_epoch)).context("actual Source directional shadow fit")?;
  if let Some(stream)=&self.streaming{stream.set_sun_shadow_interest(self.scene_epoch,&mvp.world.index,input.interest)?;input.coverage_ready=stream.sun_shadow_status(self.scene_epoch).coverage_ready;}
  packet.sun=Some(input);
  Ok(packet)
 }
}
