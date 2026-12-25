//! Source UNDER joins the existing accepted actual vehicle picture, never physics.
use crate::{App,native_vehicle_lights::{Key,State}};
use anyhow::{Context,Result,ensure};

/// Actual already-prepared plain/parked placement. It consumes no Source ID
/// lease or floor query. Future admitted logical parking calls this same seam.
pub(crate) fn accepted_ground(state:&mut State,key:Key,car:&sop_core::driving::Car,ground:sop_core::presentation::Transform,body_height:f64)->Result<()>{
 ensure!(car.four_wheel().is_some()&&body_height.is_finite(),"actual Source under-car four-wheel picture");
 if !state.shade_eligible(key,[car.x,car.y],ground.origin[2]){return Ok(());}
 let d=car.dimensions();let picture=sop_render::car_shade::Instance::from_ground(ground,d.length,d.width)?;
 state.push_shade(key,picture,car.x*1.37+car.y*0.73+car.h*11.+body_height*3.1)
}
fn accepted_body(state:&mut State,key:Key,car:&sop_core::driving::Car,support:&sop_core::support::Support,body:sop_core::presentation::Transform,world:&impl sop_core::play::Ground)->Result<()>{
 if car.four_wheel().is_none()||!state.shade_in_view(key,[car.x,car.y]){return Ok(());}
 if support.level.is_none()||!support.height.is_some_and(f64::is_finite){state.pending_shade();return Ok(());}
 if !state.shade_eligible(key,[car.x,car.y],support.height.unwrap()){return Ok(());}
 let ground=if car.physical.is_some()||car.external_motion.is_some(){
  match sop_core::presentation::car_ground_transform(car,support,world){Ok(p)=>p,Err(sop_core::presentation::ExtractError::Unready)=>{state.pending_shade();return Ok(());},Err(e)=>anyhow::bail!("actual under-car ground pose: {e:?}")}
 }else{body};
 accepted_ground(state,key,car,ground,body.origin[2])
}
fn pictured(r:&sop_render::Renderer,id:sop_core::city_identity::CityActorId,car:&sop_core::driving::Car)->Result<bool>{
 let Some(body)=car.four_wheel()else{return Ok(false);};
 use sop_core::vehicle::FourWheelClass as C;
 Ok(if r.source_hatch_id()==Some(id){true}else if body.class.heavy_road(){r.heavy_road_draw_dents(id.encoded()).is_some()}
 else if matches!(body.class,C::Bus|C::Minibus){r.bus_draw_dents(id.encoded()).is_some()}
 else if crate::native_medical::source_body(id,car){r.ambulance_light_picture(id)?}
 else if crate::native_fire::source_body(id,car){r.fire_engine_light_picture(id)?}
 else if body.class==C::Police{r.police_light_picture(id)?}
 else if body.class.ordinary()&&r.near_city_cars_ready(){r.city_light_picture(id,body.class)?.is_some()}
 else{body.class.ordinary()&&r.city_cars_ready()})
}
impl App{
 pub(super) fn gather_car_shades(&mut self)->Result<()>{
  let (Some(mvp),Some(gpu))=(self.mvp.as_ref(),self.gpu.as_ref())else{return Ok(());};
  let ground=crate::GroundView::new(&mvp.world,self.streaming.as_ref());let r=&gpu.renderer;
  let lamp_view=self.street_lamps.view;let shade_view=lamp_view.context("actual Source shade view")?;let cut=self.standing_tree_cut()?;
  let owned=self.player_vehicle.city_id();let out=&mut self.street_lamps.vehicles;out.begin_shades(self.scene_epoch);out.source_shade_view(shade_view,cut,self.game.driving.then_some(owned.map_or(Key::Original,Key::City)));
  if let Some(id)=owned&&pictured(r,id,&self.game.car)?{
   let body=if let Some(b)=self.foreground_bodies.as_ref().and_then(|b|b.city_four_wheel).filter(|b|b.id==id){b.transform}
    else{match sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,&ground){Ok(p)=>p,Err(sop_core::presentation::ExtractError::Unready)=>{out.pending_shade();return out.finish_shades();},Err(e)=>anyhow::bail!("actual controlled shade picture: {e:?}")}};
   accepted_body(out,Key::City(id),&self.game.car,&self.game.car_support,body,&ground)?;
  }
  if self.player_vehicle.original_present()
   &&let (Some(b),Some(model))=(self.foreground_bodies.as_ref(),mvp.formed_hatch.as_ref())
   &&b.frame.actors[1].visible&&r.original_hatch_light_mount(model)?.is_some(){
    let (car,support)=self.player_vehicle.body(&self.game,crate::native_motion::Key::Foreground).context("actual Original shade owner")?;
    accepted_body(out,Key::Original,car,support,b.frame.actors[1].transform,&ground)?;
  }
  if let(Some(traffic),Some((motion,bridge)))=(&self.city_traffic,&self.city_motion){
   for p in bridge.merged_poses(traffic){
    // The accepted pose supplies the same strict footprint as the
    // body. Reject it before searching both car owners and the renderer.
    if owned==Some(p.id) || !out.shade_in_view(Key::City(p.id), [p.x,p.y]) {continue;}
    let v=motion.vehicle(p.id).or_else(||traffic.vehicle(p.id)).context("actual accepted shade city owner")?;
    if !pictured(r,p.id,&v.car)?{continue;}
    ensure!([v.car.x,v.car.y,v.car.h]==[p.x,p.y,p.h],"actual accepted shade city pose changed");
    accepted_body(out,Key::City(p.id),&v.car,&v.support,p.transform,&ground)?;
   }
  }
  if let Some(police)=&self.police.owner{for chase in police.cars(){let v=&chase.vehicle;
   if owned!=Some(v.id())&&r.police_light_picture(v.id())?{accepted_body(out,Key::City(v.id()),&v.car,&v.support,chase.transform,&ground)?;}
  }}
  if let Some(medical)=&self.medical.owner{for rig in medical.rigs(){let v=&rig.vehicle;
   if owned!=Some(v.id())&&r.ambulance_light_picture(v.id())?{accepted_body(out,Key::City(v.id()),&v.car,&v.support,rig.transform,&ground)?;}
  }}
  if let Some(fire)=&self.fire.owner{for rig in fire.rigs(){let v=&rig.vehicle;
   if owned!=Some(v.id())&&r.fire_engine_light_picture(v.id())?{accepted_body(out,Key::City(v.id()),&v.car,&v.support,rig.transform,&ground)?;}
  }}
  // ONE accepted logical traversal supplies shade and the same lamp/grid Body.
  // These cached floor/below scalars are the accepted Source support proof;
  // historical stopped readbacks are not a reason to query terrain again.
  // A controlled car can receive shade outside the ordinary lamp box.
  let parked_view = (!self.game.driving || owned.is_none()).then_some(shade_view);
  self.parking.visit_accepted_light(parked_view, &mut |id,car,body,ground,floor,below|{
   // The lamp view below is exactly the same strict box as the shade
   // view. A rejected peer contributes to neither bank. Keep the driven
   // exception and the separate cutaway check in accepted_ground.
   if !out.shade_in_view(Key::City(id),[car.x,car.y]) { return Ok(()); }
   let class = car.four_wheel().context("actual logical parked light class")?.class;
   // For an ordinary parked car one published body lookup proves both
   // the shade and its optics. Keep the independent service/Hatch checks
   // and the controlled shade exception outside the lamp box.
   let ordinary = class.ordinary() && r.source_hatch_id() != Some(id);
   if !ordinary && !pictured(r,id,car)? { return Ok(()); }
   let near = crate::native_vehicle_lights::in_view(shade_view, [car.x,car.y]);
   let picture = if !ordinary && !near {
    None
   } else if r.near_city_cars_ready() {
    r.city_light_picture(id,class)?
   } else {
    r.city_cars_ready().then_some((false,None))
   };
   if ordinary && picture.is_none() { return Ok(()); }
   accepted_ground(out,Key::City(id),car,*ground,body.origin[2])?;
   if near {
    if let Some((fitted,overridden))=picture {
     let models=mvp.traffic_bodies.as_ref().context("actual parked light source metadata")?;
     out.push(crate::native_vehicle_lights::Body::from_car(Key::City(id),car,
      crate::native_vehicle_lights::Mode::Loose,floor,below,*body,
      overridden.or_else(||models.headlamp_body(car.body_key())),fitted)?)?;
    }else{out.pending();}
   }
   Ok(())
  })?;
  out.finish_shades()
 }

 pub(super) fn refresh_car_shade_picture(&mut self)->Result<()>{
  if !self.options.stream||!self.options.source_atmosphere{return Ok(());}
  // Composition already gathered once before lamp/grid publication. Held
  // Source prefixes only reproject these accepted shade rows.
  let (Some(stream),Some(gpu))=(self.streaming.as_ref(),self.gpu.as_mut())else{return Ok(());};
  let Some(credit)=stream.car_shade_gpu.as_ref()else{return Ok(());};
  ensure!(stream.cache.owns_temporary_gpu(credit)&&credit.bytes()>=sop_render::car_shade::GPU_BYTES,"actual same-Cache under-car region absent");
  if !gpu.renderer.car_shade_ready()
   && let Err(error)=self.runtime.block_on(gpu.renderer.prepare_car_shade()){
    // Queue timeout must not escape through a dropped permit/map. Retire this
    // actual device while Streaming still owns the prepaid region. Body/Scene
    // authority is not modified; the normal error path reports the real cause.
    if let Some((_,mut gpu))=crate::native_gpu_retirement::take(&mut self.gpu,&mut self.generation).map_err(anyhow::Error::msg)?{gpu.destroy_device();drop(gpu);}
    return Err(error.context("required Source under-car bank"));
  }
  let map=stream.index();let rows=self.street_lamps.vehicles.shade_picture();
  // Keys are retained provenance of this accepted picture. No current Car/ID
  // lookup is allowed here: a held Source prefix may already have retired IDs.
  ensure!(rows.len()<=sop_render::car_shade::MAX,"Source under-car whole picture cap");
  gpu.renderer.stage_car_shade(map,self.scene_epoch,self.street_lamps.vehicles.shade_sequence(),rows.iter().map(|r|r.picture))
 }
 pub(super) fn car_shade_status(&self)->serde_json::Value{serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ground_pending":self.street_lamps.vehicles.shade_pending(),"accepted_rows":self.street_lamps.vehicles.shade_picture().len(),"selected_candidates":self.street_lamps.vehicles.shade_candidates(),"source_limited":self.street_lamps.vehicles.shade_candidates().saturating_sub(sop_render::car_shade::MAX),"logical_input_credit":self.street_lamps.vehicles.logical_credit(),"accepted_keys":self.street_lamps.vehicles.shade_picture().iter().take(8).map(|r|r.key).collect::<Vec<_>>(),"renderer":self.gpu.as_ref().and_then(|g|g.renderer.car_shade_status()),"credit":self.streaming.as_ref().and_then(|s|s.car_shade_gpu.as_ref()).map(|p|p.bytes()),"source_mover":false})}
}
