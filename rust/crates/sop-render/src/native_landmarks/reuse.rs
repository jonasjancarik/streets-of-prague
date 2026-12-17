//! An unchanged admitted landmark aliases its actual immutable GPU bank.
//! Each page keeps its own Source ticket/World; ONE external Cache receipt
//! follows the bank through cancelled aliases and the last real Queue fence.
use super::*;
use sop_world::streaming::{Cache,TemporaryGpu};
pub(super) struct Owner {loan:Option<TemporaryGpu>,queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,buffers:u64,textures:u64}
impl Drop for Owner {
 fn drop(&mut self){if let Some(loan)=self.loan.take(){
  let lost=self.loss.is_lost()||self.loss.observe_retired().ok().flatten().is_some();
  crate::pages::fallback_retirement::retire(Box::new(loan),lost,||{self.queue.submit([]);},|loan|self.queue.on_submitted_work_done(move||drop(loan)));
 }}
}
// The two wrapper vectors/image arrays overlap only during this synchronous
// handoff. Arc allocation, loan/Box and callback headers are prepaid in the
// existing per-model PAGE_ALLOWANCE (including cold/recovery's larger scratch).
const _:()=assert!(2*std::mem::size_of::<GpuModel>()+16*std::mem::size_of::<GpuImage>()
 +std::mem::size_of::<Owner>()+2*std::mem::size_of::<usize>()+6*std::mem::size_of::<Box<dyn FnOnce()+Send>>()
 +std::mem::size_of::<[Vec<GpuImage>;sop_world::landmarks::MAX_REPLACEMENTS]>()
 +std::mem::size_of::<TemporaryGpu>()+2*std::mem::size_of::<Vec<GpuModel>>()<=PAGE_ALLOWANCE);
impl GpuModel {
 pub(crate) fn shared_buffer_bytes(&self)->u64{if self.shared.is_some(){self.buffer_bytes()}else{0}}
}
impl crate::Renderer {
 // A bank can appear in both retained and private pages, but has one physical
 // allocation. Count it once without a per-frame set/allocation or new registry.
 pub(crate) fn shared_landmark_bytes(&self)->(u64,u64){
  let (mut buffers,mut textures)=(0,0);
  for (ticket,page) in &self.pages{
   if let Some(owner)=page.landmarks.first().and_then(|m|m.shared.as_ref())
    &&!self.pages.range(..ticket).any(|(_,p)|p.landmarks.first().and_then(|m|m.shared.as_ref()).is_some_and(|old|Arc::ptr_eq(old,owner))){buffers+=owner.buffers;textures+=owner.textures;}
  }
  (buffers,textures)
 }

 /// No allocation or mutation. Every element must match the complete ordered
 /// admitted bank; partial/foreign/unacknowledged models take the cold path.
 pub fn reusable_landmark_gpu_bytes<T>(&self,cache:&Cache<T>,old:Ticket,world:&Arc<World>)->Result<usize>{
  self.poll_device_loss()?;
  let Some(page)=self.pages.get(&old).filter(|p|p.ready)else{return Ok(0);};
  if !cache.resident(old.tile).is_some_and(|r|r.ticket==old)||page.landmarks.is_empty()
   ||page.landmark_expected!=Some(world.landmarks.replacements.len())||page.landmarks.len()!=world.landmarks.replacements.len(){return Ok(0);}
  let Some(kit)=&self.native_landmarks else{return Ok(0);};kit.check(self)?;
  let mut total=0usize;
  for (gpu,next) in page.landmarks.iter().zip(&world.landmarks.replacements){
   if gpu.check().is_err(){return Ok(0);}
   let Some(source)=gpu.source.upgrade()else{return Ok(0);};let Some(previous)=gpu.world.upgrade()else{return Ok(0);};
   if gpu.ticket!=old||next.tile!=old.tile||!Arc::ptr_eq(&previous.index,&world.index)
    ||source.digest!=next.digest||source.ipr_digest!=next.ipr_digest||!Arc::ptr_eq(&source.model,&next.model)
    ||!next.model.owns(&world.index)||gpu.bytes()!=next.model.gpu_bytes() as u64{return Ok(0);}
   if let Some(owner)=&gpu.shared&& !owner.loan.as_ref().is_some_and(|p|cache.owns_temporary_gpu(p)){return Ok(0);}
   if !match (&page.landmarks[0].shared,&gpu.shared){(None,None)=>true,(Some(a),Some(b))=>Arc::ptr_eq(a,b),_=>false}{return Ok(0);}
   total=total.checked_add(usize::try_from(gpu.bytes())?).context("shared landmark bank invoice")?;
  }
  Ok(total)
 }
 /// Only actual aliases whose receipt belongs to THIS Cache can be omitted
 /// from its per-page resident invoice. The external loan remains fully paid.
 pub fn external_landmark_gpu_bytes<T>(&self,cache:&Cache<T>,world:&Arc<World>)->usize{
  let weak=Arc::downgrade(world);
  self.pages.values().find(|p|p.landmark_world.as_ref().is_some_and(|w|w.ptr_eq(&weak))).map_or(0,|p|
   p.landmarks.iter().filter(|m|m.shared.as_ref().is_some_and(|o|o.loan.as_ref().is_some_and(|p|cache.owns_temporary_gpu(p))))
    .map(|m|m.bytes() as usize).sum())
 }
 /// Called only after candidate CPU metadata and its new non-landmark GPU
 /// invoice were admitted. Transfer current credit BEFORE the first alias.
 pub fn reuse_tile_landmarks<T>(&mut self,cache:&mut Cache<T>,old:Ticket,next:Ticket,world:&Arc<World>)->Result<bool>{
  ensure!(old.tile==next.tile&&next.generation>old.generation,"shared landmark replacement ticket");
  let bytes=self.reusable_landmark_gpu_bytes(cache,old,world)?;if bytes==0{return Ok(false);}
  self.expect_tile_landmarks(next,world)?;
  ensure!(self.pages[&next].landmarks.is_empty(),"shared landmark candidate already populated");
  let n=world.landmarks.replacements.len();
  let mut models=Vec::new();models.try_reserve_exact(n)?;
  let mut images:[Vec<GpuImage>;sop_world::landmarks::MAX_REPLACEMENTS]=std::array::from_fn(|_|Vec::new());
  for (to,from) in images.iter_mut().zip(&self.pages[&old].landmarks){to.try_reserve_exact(from.images.len())?;ensure!(to.capacity()==from.images.len(),"shared landmark exact image header capacity");}
  ensure!(models.capacity()==n,"shared landmark exact wrapper capacity");
  let owner=if let Some(owner)=&self.pages[&old].landmarks[0].shared{owner.clone()}else{
   let loan=cache.retire_fine_gpu_bytes(old,bytes)?;
   let buffers=self.pages[&old].landmarks.iter().map(GpuModel::buffer_bytes).sum();
   let textures=self.pages[&old].landmarks.iter().map(GpuModel::texture_bytes).sum();
   let owner=Arc::new(Owner{loan:Some(loan),queue:self.queue.clone(),loss:self.device_loss.clone(),buffers,textures});
   for gpu in &mut self.pages.get_mut(&old).unwrap().landmarks{gpu.shared=Some(owner.clone());}owner
  };
  // No fallible operation or allocation follows the current-owner transfer.
  for ((gpu,source),mut images) in self.pages[&old].landmarks.iter().zip(&world.landmarks.replacements).zip(images){
   for image in &gpu.images{images.push(GpuImage{texture:image.texture.clone(),style:image.style.clone(),bind:image.bind.clone()});}
   models.push(GpuModel{upload:None,shared:Some(owner.clone()),ticket:next,source:Arc::downgrade(source),world:Arc::downgrade(world),minute:std::sync::atomic::AtomicU32::new(u32::MAX),vertices:gpu.vertices.clone(),indices:gpu.indices.clone(),count:gpu.count,images,bounds:gpu.bounds,texture_bytes:gpu.texture_bytes});
  }
  self.pages.get_mut(&next).unwrap().landmarks=models;
  Ok(true)
 }
}
