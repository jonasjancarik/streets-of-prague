//! Optional Source caster coverage uses the ordinary cache publisher. Required
//! gameplay/collision/support always wins; this owner never requests a Scene job.
use super::*;
use std::sync::{Mutex,Weak};
use sop_render::sun_shadows::Interest;
pub(super) struct ShadowInterest {epoch:u32,map:Weak<MapIndex>,interest:Interest}
pub(super) const BYTES:usize=std::mem::size_of::<Mutex<Option<ShadowInterest>>>();
#[derive(serde::Serialize)]
pub struct Status {pub requested:bool,pub current_owner:bool,pub current_epoch:bool,pub clipped_map_edges:bool,pub undeclared_cells:usize,pub epoch:Option<u32>,pub interest:Option<Interest>,pub tiles:usize,pub resident:usize,pub ready:usize,pub bounds_valid:bool,pub coverage_ready:bool}
impl Streaming {
 pub fn set_sun_shadow_interest(&self,epoch:u32,map:&Arc<MapIndex>,interest:Interest)->Result<()>{
  anyhow::ensure!(Arc::ptr_eq(map,&self.index)&&interest.centre.into_iter().chain(interest.bounds.into_iter().flatten()).all(f64::is_finite)&&(0..2).all(|a|interest.bounds[0][a]<=interest.bounds[1][a]),"sun shadow current source map/bounds");
  let mut old=self.shadow_interest.lock().unwrap();
  if old.as_ref().is_none_or(|s|s.epoch!=epoch||s.interest!=interest){*old=Some(ShadowInterest{epoch,map:Arc::downgrade(map),interest});}
  Ok(())
 }
 pub fn clear_sun_shadow_interest(&self){*self.shadow_interest.lock().unwrap()=None;}
 pub fn sun_shadow_status(&self,epoch:u32)->Status{
  let state=self.shadow_interest.lock().unwrap();
  let bounds=self.index.countryside.as_ref().map_or([-self.index.origin[0],-self.index.origin[1],self.index.size[0]-self.index.origin[0],self.index.size[1]-self.index.origin[1]],|c|c.bounds());
  let mut status=Status{requested:state.is_some(),current_epoch:state.as_ref().is_some_and(|s|s.epoch==epoch),clipped_map_edges:state.as_ref().is_some_and(|s|(0..2).any(|a|s.interest.bounds[0][a]<bounds[a]||s.interest.bounds[1][a]>bounds[a+2])),undeclared_cells:0,current_owner:state.as_ref().is_some_and(|s|s.map.ptr_eq(&Arc::downgrade(&self.index))),epoch:state.as_ref().map(|s|s.epoch),interest:state.as_ref().map(|s|s.interest),tiles:0,resident:0,ready:0,bounds_valid:false,coverage_ready:false};
  if let Some(s)=state.as_ref().filter(|_|status.current_owner&&status.current_epoch){status.bounds_valid=self.visit_shadow_tiles(s.interest,|id,available|{if !available{status.undeclared_cells+=1;return;}status.tiles+=1;if let Some(r)=self.cache.resident(id){status.resident+=usize::from(r.payload.is_some());status.ready+=usize::from(r.payload.is_some()&&matches!(r.readiness,Readiness::Coarse|Readiness::Fine));}});}
  status.coverage_ready=status.requested&&status.current_owner&&status.current_epoch&&!status.clipped_map_edges&&status.undeclared_cells==0&&status.bounds_valid&&status.tiles>0&&status.ready==status.tiles;
  status
 }
 fn visit_shadow_tiles(&self,interest:Interest,mut visit:impl FnMut(TileId,bool))->bool{
  let index=&self.index;let limits=index.grid_limits();let mut lo=[0i32;2];let mut hi=[0i32;2];
  for a in 0..2 {lo[a]=((interest.bounds[0][a]+index.origin[a])/index.tile).floor().clamp(f64::from(limits[0][a]),f64::from(limits[1][a]))as i32;hi[a]=((interest.bounds[1][a]+index.origin[a])/index.tile).floor().clamp(f64::from(limits[0][a]),f64::from(limits[1][a]))as i32;}
  if !TileId(lo[0],lo[1]).cells_through(TileId(hi[0],hi[1])).is_some_and(|n|n<=49){return false;}
  for i in lo[0]..=hi[0]{for j in lo[1]..=hi[1]{let tile=TileId(i,j);let bounds=[[f64::from(i)*index.tile-index.origin[0],f64::from(j)*index.tile-index.origin[1]],[(f64::from(i)+1.)*index.tile-index.origin[0],(f64::from(j)+1.)*index.tile-index.origin[1]]];if interest.intersects(bounds){let available=index.tile_bounds(tile).is_some_and(|b|self.coverage.at([(b[0]+b[2])*0.5,(b[1]+b[3])*0.5])==Some(tile));visit(tile,available);}}}
  true
 }
 pub(super) fn visit_sun_render_interest(&self,mut visit:impl FnMut(TileId)){
  let state=self.shadow_interest.lock().unwrap();let Some(s)=state.as_ref().filter(|s|s.map.ptr_eq(&Arc::downgrade(&self.index)))else{return;};
  self.visit_shadow_tiles(s.interest,|tile,available|{if available{visit(tile);}});
 }
 pub(super) fn add_shadow_demands(&self,demand:&mut Vec<sop_world::streaming::Demand>){
  let state=self.shadow_interest.lock().unwrap();let Some(s)=state.as_ref().filter(|s|s.map.ptr_eq(&Arc::downgrade(&self.index)))else{return;};
  self.visit_shadow_tiles(s.interest,|tile,available|{if !available{return;}
    if let Some(row)=demand.iter_mut().find(|d|d.tile==tile){row.gpu_requested=true;}else{tracing::trace!(target:"sop_native::interest",?tile,"shadow");demand.push(sop_world::streaming::Demand{ cpu_required: false, gpu_requested: true,tile,priority:1900,required:false});}});
 }
}
