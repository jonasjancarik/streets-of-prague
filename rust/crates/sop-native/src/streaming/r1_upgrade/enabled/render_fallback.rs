//! A real old render image is independent of newly accepted collision World/IR.
use super::*;
use std::mem::size_of;
// Field order destroys actual old payload before its final accounting owners.
struct Retained {tile:Option<PreparedTile>,cpu:Option<TemporaryCpu>,gpu:Option<TemporaryGpu>,_headers:Arc<TemporaryCpu>,_map_scope:Option<Arc<crate::native_physics_main::MapScope>>}
struct Fallback {
    old:Ticket,next:Ticket,epoch:u64,digest:[u8;32],
    world:Weak<World>,old_world:Weak<World>,owner:sop_render::RendererOwner,
    cpu_bytes:usize,gpu_bytes:usize,probe_ready:bool,
}
impl Fallback {
    fn current(&self,cache:&Cache<PreparedTile>,epoch:u64)->bool{
        self.epoch==epoch&&cache.resident(self.next.tile).is_some_and(|r|r.ticket==self.next&&r.payload.as_ref().is_some_and(|p|p.source_digest==self.digest&&self.world.as_ptr()==Arc::as_ptr(&p.world)))
    }
}
#[derive(Default)]
pub(super) struct Fallbacks{rows:Vec<Fallback>}
pub(crate) const CPU_BYTES:usize=size_of::<Fallbacks>()+49*(size_of::<Fallback>()+size_of::<Retained>()+2*size_of::<usize>()+sop_render::TILE_FALLBACK_CPU_BYTES);
impl State {
    pub(crate) fn fallback_ticket(&self,cache:&Cache<PreparedTile>,ticket:Ticket)->Option<Ticket>{
        self.fallbacks.rows.iter().find(|f|f.next==ticket&&f.current(cache,self.epoch)&&f.old_world.strong_count()>0).map(|f|f.old)
    }
    pub(crate) fn fallback_probe_ready(&self,cache:&Cache<PreparedTile>,ticket:Ticket)->Option<bool>{self.fallback_ticket(cache,ticket).and_then(|_|self.fallbacks.rows.iter().find(|f|f.next==ticket).map(|f|f.probe_ready))}
    pub(crate) fn fallback_bytes(&self,cache:&Cache<PreparedTile>,ticket:Ticket)->Option<usize>{
        self.fallback_ticket(cache,ticket).and_then(|_|self.fallbacks.rows.iter().find(|f|f.next==ticket).map(|f|f.gpu_bytes))
    }
    pub(crate) fn fallback_status(&self)->serde_json::Value{serde_json::json!(self.fallbacks.rows.iter().map(|f|serde_json::json!({"old":f.old,"current":f.next,"epoch":f.epoch,"retained_cpu_bytes":f.cpu_bytes,"retained_gpu_bytes":f.gpu_bytes,"new_fine_ready":false})).collect::<Vec<_>>())}
    pub(super) fn rebind_fallback_epoch(&mut self,cache:&Cache<PreparedTile>,epoch:u64){
        // Ordinary Scene reset can retain this same immutable Cache/ticket/map.
        // Only the exact still-current CPU owner permits the epoch handoff.
        for f in &mut self.fallbacks.rows{if f.current(cache,self.epoch){f.epoch=epoch;}}
    }
    pub(crate) fn forget_fallbacks(&mut self){self.fallbacks.rows.clear();}
}
// A completed Scene must not retain the sole Source lane while the render
// union still needs real CPU packets from that lane. Keep the atomic path
// only when BOTH its current pages and its candidate are actually funded.
fn atomic_image_scene_ready(base_complete:bool,claim:Option<usize>,quote:usize)->bool{base_complete&&claim.is_some_and(|bytes|bytes>=quote)}
impl Streaming {
    /// Genuine older image only: this never certifies new Fine preparation.
    pub(crate) fn coarse_image_ready(&self,ticket:Ticket)->bool{
        self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&r.payload.is_some()&&(matches!(r.readiness,Readiness::Coarse|Readiness::Fine)||self.upgrades.fallback_ticket(&self.cache,ticket).is_some()))
    }
    pub(crate) fn retire_render_fallbacks(&mut self,renderer:&mut Renderer)->Result<()>{
        let mut i=0;
        while i<self.upgrades.fallbacks.rows.len(){
            let f=&self.upgrades.fallbacks.rows[i];
            let current=f.current(&self.cache,self.upgrades.epoch);
            let replaced=current&&self.cache.resident(f.next.tile).is_some_and(|r|matches!(r.readiness,Readiness::Coarse|Readiness::Fine))&&renderer.tile_page_bytes(f.next).is_some();
            if !current||replaced||!f.owner.current(renderer){
                // The old Page itself owns payload+loans. Its drop flushes all
                // uses and refunds only after the actual Queue acknowledgement.
                self.wires.retire(f.old);
                self.shades.retire_render(f.old,renderer);self.water.retire_render(f.old,renderer);
                self.tram_rails.retire_render(f.old,renderer);self.tram_bed.retire_render(f.old,renderer);
                renderer.retire_tile(f.old);
                self.upgrades.fallbacks.rows.remove(i);
            }else{i+=1;}
        }Ok(())
    }
    pub(super) fn publish_collision_before_image(&mut self,physics:&mut Physics,renderer:&mut Renderer,pending:&mut Pending,continuation:Option<(u64,u64)>,next_room:usize)->Result<bool>{
        if !pending.key.scene||pending.charged||pending.uploaded!=0||pending.gpu_owner.is_some(){return Ok(false);}
        let old=pending.key.replacement.old();let next=pending.key.replacement.next();
        // Keep the existing atomic image+Scene publication when it is funded.
        // Split for unpaid-next OR unknown-current packets; retain every old Page
        // and its genuine loans while missing required CPU packets are built.
        let Some(quote)=self.required_gpu.candidate.filter(|q|q.ticket==old&&q.next==next&&q.render&&!q.charged).and_then(|q|q.bytes)else{return Ok(false);};
        if atomic_image_scene_ready(self.required_gpu.base_complete,self.required_gpu.claim.as_ref().map(TemporaryGpu::bytes),quote){return Ok(false);}
        let Some(candidate)=pending.candidate.as_ref()else{return Ok(false);};
        let Some(prior)=self.cache.resident(old.tile).filter(|r|matches!(r.readiness,Readiness::Coarse|Readiness::Fine)).and_then(|r|r.payload.as_ref())else{return Ok(false);};
        // A live quality change still requires its complete image transaction.
        if prior.world.render_spacing!=candidate.tile.world.render_spacing||prior.world.render_roof_clutter!=candidate.tile.world.render_roof_clutter||prior.source_digest!=candidate.tile.source_digest{return Ok(false);}
        ensure!(candidate.cooked.is_some(),"required collision publication lost actual cooked IR");
        ensure!(candidate._map_scope.as_ref().is_some_and(|scope|scope.uses_cache(&self.cache)),"retained render fallback requires its actual paid shared-map owner");
        ensure!(self.upgrades.fallbacks.rows.len()<49&&!self.upgrades.fallbacks.rows.iter().any(|f|f.next.tile==old.tile),"complete retained render fallback owner bound");
        if self.upgrades.fallbacks.rows.capacity()<49{self.upgrades.fallbacks.rows.try_reserve_exact(49-self.upgrades.fallbacks.rows.len())?;}
        // Both boxes/row storage are included in the cold metadata prepayment.
        let mut retained=Box::new(Retained{tile:None,cpu:None,gpu:None,_headers:self._cpu_admission_charge.clone(),_map_scope:candidate._map_scope.clone()});
        let world=Arc::downgrade(&candidate.tile.world);let old_world=Arc::downgrade(&prior.world);let digest=candidate.tile.source_digest;
        let cpu_bytes=self.cache.resident(old.tile).unwrap().cpu_bytes;let gpu_bytes=self.cache.resident(old.tile).unwrap().gpu_bytes;
        // The fallback keeps the old CPU owner as well as the new resident.
        // Do not promise the next cook using the old owner's future refund.
        let Some(room)=next_room.checked_add(cpu_bytes) else{return Ok(false);};
        if !self.cache.replacement_leaves_temporary_room(&pending.key.replacement,candidate.tile.cpu_budget_bytes,&candidate._permit,room){return Ok(false);}
        let probe_ready=prior.facade_error.is_none()&&prior.shell.is_ok()&&prior.world.source_roof_readiness().is_ready();
        let owner=renderer.owner_stamp();let page=renderer.prepare_tile_fallback(old)?;
        physics::expect(physics,pending.key.epoch,next,true)?;pending.scene_expected=true;
        let mut candidate=pending.candidate.take().unwrap();
        let mut commit=self.cache.prepare_reserved_replacement(&pending.key.replacement,candidate.tile.cpu_budget_bytes,0,&mut candidate._permit)?;
        let (view,backing)=commit.staging();
        let scene=physics::install(physics,pending.key.epoch,next,candidate.cooked.take(),backing,continuation,candidate.shape_credit.take())?;
        if let Some(scene)=scene{scene.publish(view, &candidate.tile);}
        let (tile,cpu,gpu)=commit.publish_collision_retaining_render(candidate.tile);
        retained.tile=Some(tile);retained.cpu=Some(cpu);retained.gpu=Some(gpu);
        page.publish(retained);
        self.upgrades.fallbacks.rows.push(Fallback{old,next,epoch:pending.key.epoch,digest,world,old_world,owner,cpu_bytes,gpu_bytes,probe_ready});
        // Semantic consumers must observe the new ticket/World. The old render
        // resources continue solely under their original page and paid owners.
        self.navigation.replace_world(old,next,&self.cache);self.uploads.remove(&old);
        for ticket in &mut self.constructor_tickets{if *ticket==Some(old){*ticket=Some(next);}}
        self.constructor_replacement=Some(pending.key.replacement.clone());
        drop(candidate._permit);
        self.geometry_changed();self.upgrades.published+=1;self.upgrades.error=None;self.upgrades.wait=None;
        Ok(true)
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 use sop_world::streaming::{Budget,Demand};
 #[test]
 fn reset_scene_join_cannot_block_its_missing_required_render_packets(){
  // Frozen R179: existing69_51:g72, epoch3 cooked candidate:g100,
  // candidate claim15,381,952B fits, but seven required CPU pages are unknown.
  const QUOTE:usize=15_381_952;
  assert!(!atomic_image_scene_ready(false,Some(QUOTE),QUOTE));
  assert!(atomic_image_scene_ready(true,Some(QUOTE),QUOTE));
  assert!(!atomic_image_scene_ready(true,Some(QUOTE-1),QUOTE));
  let old_id=TileId(69,51);let missing=TileId(69,52);
  let mut cache=Cache::new(Budget{tiles:2,jobs:1,cpu_bytes:128,gpu_bytes:64}).unwrap();
  cache.reconcile([Demand{tile:old_id,priority:0,required:true,cpu_required:true,gpu_requested:true}]).unwrap();
  let old=cache.requests()[0];assert!(cache.finish(old,Ok(("exact old picture World",20))));assert!(cache.coarse_ready(old,12));
  let key=cache.begin_replacement(old,0).unwrap();let mut worker=cache.reserve_temporary_cpu(64).unwrap();
  cache.reconcile([old_id,missing].map(|tile|Demand{tile,priority:0,required:true,cpu_required:true,gpu_requested:true})).unwrap();
  assert!(cache.requests().is_empty(),"joined Scene still owns the single Source job slot");
  let (picture,cpu,gpu)=cache.prepare_reserved_replacement(&key,24,0,&mut worker).unwrap().publish_collision_retaining_render("exact new cooked World");
  drop(worker);
  let row=cache.resident(old_id).unwrap();assert_eq!(row.ticket,key.next());assert_eq!(row.readiness,Readiness::Collision);assert_eq!(row.payload,Some("exact new cooked World"));
  assert_eq!(picture,"exact old picture World");assert_eq!((cpu.bytes(),gpu.bytes()),(20,12));assert_eq!(cache.counts().cpu_bytes,44);
  assert!(!cache.playable(old_id),"collision publication never claims a new ready image");
  let requests=cache.requests();assert_eq!(requests.len(),1);assert_eq!(requests[0].tile,missing);
  assert!(cache.finish(requests[0],Ok(("actual missing required packet",8))));assert!(cache.coarse_ready(requests[0],4));
  assert_eq!(cache.resident(missing).unwrap().payload,Some("actual missing required packet"));
  assert_eq!((cpu.bytes(),gpu.bytes()),(20,12),"the missing page never spends the old picture loans");
  assert!(!cache.cancel_replacement(&key),"published Scene cannot be cancelled by stale worker completion");
  let _=picture;drop((cpu,gpu));assert_eq!(cache.counts().cpu_bytes,32);assert_eq!(cache.gpu_limit(),64);
 }
}
