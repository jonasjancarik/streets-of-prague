//! Source UNDER joins the existing accepted actual vehicle picture, never physics.
use crate::App;
use anyhow::{Context,Result,ensure};
impl App{
 pub(super) fn refresh_car_shade_picture(&mut self)->Result<()>{
  if !self.options.stream||!self.options.source_atmosphere{return Ok(());}
  let (Some(stream),Some(gpu))=(self.streaming.as_ref(),self.gpu.as_mut())else{return Ok(());};
  let Some(credit)=stream.car_shade_gpu.as_ref()else{return Ok(());};
  ensure!(stream.cache.owns_temporary_gpu(credit)&&credit.bytes()>=sop_render::car_shade::GPU_BYTES,"actual same-Cache under-car region absent");
  if !gpu.renderer.car_shade_ready(){
   if let Err(error)=self.runtime.block_on(gpu.renderer.prepare_car_shade()){
    // Queue timeout must not escape through a dropped permit/map. Retire this
    // actual device while Streaming still owns the prepaid region. Body/Scene
    // authority is not modified; the normal error path reports the real cause.
    if let Some((_,gpu))=crate::native_gpu_retirement::take(&mut self.gpu,&mut self.generation).map_err(anyhow::Error::msg)?{gpu.renderer.device.destroy();drop(gpu);}
    return Err(error.context("required Source under-car bank"));
   }
  }
  let map=stream.index();let rows=self.street_lamps.vehicles.shade_picture();
  // Keys are retained provenance of this accepted picture. No current Car/ID
  // lookup is allowed here: a held Source prefix may already have retired IDs.
  ensure!(rows.len()<=sop_render::car_shade::MAX,"Source under-car whole picture cap");
  gpu.renderer.stage_car_shade(map,self.scene_epoch,self.street_lamps.vehicles.shade_sequence(),rows.iter().map(|r|r.picture))
 }
 pub(super) fn car_shade_status(&self)->serde_json::Value{serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"ground_pending":self.street_lamps.vehicles.shade_pending(),"accepted_rows":self.street_lamps.vehicles.shade_picture().len(),"accepted_keys":self.street_lamps.vehicles.shade_picture().iter().take(8).map(|r|r.key).collect::<Vec<_>>(),"renderer":self.gpu.as_ref().and_then(|g|g.renderer.car_shade_status()),"credit":self.streaming.as_ref().and_then(|s|s.car_shade_gpu.as_ref()).map(|p|p.bytes()),"source_mover":false})}
}
