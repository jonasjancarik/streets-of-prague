//! Browser adapter only: physical Source custody is independent of page images.
//! Generic Scene pins and non-overhead/secondary rendering keep their policies.
use anyhow::{Result,ensure};
use sop_core::Camera;
use sop_world::{MapIndex,streaming::{Cache,Demand,Readiness,TileId},tile_job::PreparedTile};
use std::sync::Arc;

#[derive(Clone,Copy)]
pub(crate) struct View {matrix:[[f32;4];4],epoch:u64}
impl View {
    /// Host supplies Game's pure current overhead camera plus its actual zoom
    /// and target aspect. Never extrapolate this from an eye tile or a body pin.
    pub fn overhead(camera:Camera,aspect:f32,epoch:u64)->Result<Self>{
        ensure!(epoch!=0&&aspect.is_finite()&&aspect>0.&&(1. ..179.).contains(&camera.fov)&&camera.near>0.&&camera.near<4000.
            &&camera.eye.into_iter().chain(camera.target).chain(camera.up).chain([camera.fov,camera.near]).all(f64::is_finite)
            &&camera.eye[1]>camera.target[1]&&(camera.eye[0]-camera.target[0]).abs()<0.01
            &&(camera.eye[2]-camera.target[2]).abs()<0.01&&camera.up==[0.,0.,-1.],"actual overhead render-demand inputs");
        let matrix=camera.matrix(aspect);ensure!(matrix.iter().flatten().all(|v|v.is_finite()),"finite overhead render-demand matrix");
        Ok(Self{matrix,epoch})
    }
    pub fn matches(self,epoch:u64)->bool{self.epoch==epoch}
    pub fn for_frame(self,epoch:u64,secondary:bool)->Option<Self>{(self.matches(epoch)&&!secondary).then_some(self)}
    pub fn physical(self,mut demand:Demand)->Demand{
        demand.cpu_required|=demand.required;
        demand.required=false;demand.gpu_requested=false;demand
    }
    /// Empty/unknown/nonfinite output cannot prove invisibility. Every actual
    /// chunk uses the SAME homogeneous clip test as its renderer draw.
    pub fn visible(self,tile:&PreparedTile,index:&Arc<MapIndex>)->bool{
        !Arc::ptr_eq(&tile.world.index,index)||tile.chunks.is_empty()
            // These separately drawn owners are not the plain chunk transport.
            // Preserve their complete image interest until explicitly qualified.
            ||!tile.close.is_empty()||!tile.world.landmarks.replacements.is_empty()
            ||tile.chunks.iter().any(|c|!c.bounds.iter().flatten().all(|n|n.is_finite())||c.visible(self.matrix))
            ||tile.facade_chunks.iter().any(|c|!c.geometry.bounds.iter().flatten().all(|n|n.is_finite())||c.visible(self.matrix))
    }
    /// At most the existing nine residents; borrowed immutable chunks, no bank
    /// copies, allocation, new cache or weaker CPU/physics publication proof.
    pub fn require_visible(self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,demand:&mut Vec<Demand>)->Result<()>{
        for r in cache.residents(){
            if r.readiness==Readiness::Failed{continue;}
            if r.payload.as_ref().is_none_or(|p|self.visible(p,index)){
                require(demand,r.ticket.tile)?;
            }
        }
        Ok(())
    }
}
fn require(demand:&mut Vec<Demand>,tile:TileId)->Result<()>{
    if let Some(d)=demand.iter_mut().find(|d|d.tile==tile){d.required=true;d.gpu_requested=true;d.priority=0;}
    else{
        // Same already-paid plan Vec; never introduce unquoted growth here.
        ensure!(demand.len()<demand.capacity(),"render demand existing plan capacity");
        demand.push(Demand{tile,priority:0,required:true,cpu_required:false,gpu_requested:true});
    }
    Ok(())
}
