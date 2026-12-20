//! Scheduled purposes use the one SourceJob and the actual Cache/City Graph.
use super::*;
use crate::scheduled_bus::{self as bus,Key as BusKey,Purpose};
use std::mem::size_of;
pub(super) const CAPTION_QUEUE:usize=1_048_648;
#[derive(Default)]pub(crate) struct BusJobs{
 pub models:Option<Arc<crate::van::BusFamily>>,pub catalogue:Option<Arc<bus::Prepared>>,
 pub bank:Option<bus::Bank>,pub pending:Option<BusKey>,pub serial:u64,pub error:Option<String>,
 pub caption_gpu:Option<TemporaryGpu>,
}
fn headers()->usize{size_of::<bus::Work>()+size_of::<sop_render::stop_signs::StopSignsRequest>()+size_of::<bus::Finished>()+size_of::<SourceJob>()+size_of::<SourceResult>()+1024}
impl State{
 pub(crate) fn bus_cpu_bytes(&self)->usize{
  let current=self.traffic.as_ref().and_then(|c|c.buses.as_deref());
  let candidate=self.arrival.as_ref().and_then(|a|a.city.buses.as_deref());
  let current_pool=current.map_or(0,|b|b.owner.pool.cpu_bytes());
  let candidate_pool=candidate.filter(|b|current.is_none_or(|a|!a.owner.pool.same_owner(&b.owner.pool))).map_or(0,|b|b.owner.pool.cpu_bytes());
  self.buses.catalogue.as_ref().map_or(0,|p|p.service.cache_owned_bytes())
   +self.buses.bank.as_ref().map_or(0,|b|b.cpu.bytes()+b.picture.as_ref().map_or(0,|p|p.cpu.bytes()))
   +current.map_or(0,|b|b.private_cpu_bytes())+current_pool+candidate_pool
 }
 pub(crate) fn install_bus_family(&mut self,models:Option<Arc<crate::van::BusFamily>>)->Result<()>{
  if self.index.area!="praha"{return Ok(());}
  let Some(models)=models else{return Ok(())};ensure!(models.owns_cache(&self.cache),"scheduled bus model actual Cache");
  ensure!(self.buses.models.is_none(),"one scheduled bus immutable family");
  let gpu=self.cache.reserve_temporary_gpu(CAPTION_QUEUE).context("scheduled caption single-flight recurring Queue prepayment")?;
  self.buses.models=Some(models);self.buses.caption_gpu=Some(gpu);Ok(())
 }
 fn bus_key(&mut self,epoch:u64,purpose:Purpose)->Result<BusKey>{
  ensure!(self.buses.pending.is_none(),"scheduled bus one Source work owner");
  self.buses.serial=self.buses.serial.checked_add(1).context("scheduled bus work serial")?;
  let key=BusKey{epoch,serial:self.buses.serial,purpose};self.buses.pending=Some(key);Ok(key)
 }
 pub(super) fn bus_job(&mut self,r:&sop_render::Renderer)->Result<Option<(BusKey,TemporaryCpu,bus::Work)>>{
  let Some(models)=self.buses.models.clone()else{return Ok(None)};
  if self.buses.pending.is_some()||self.buses.error.is_some(){return Ok(None);}
  let candidate=self.arrival.is_some();
  let Some(city)=self.arrival.as_mut().map(|a|&mut a.city).or(self.traffic.as_mut())else{return Ok(None)};
  let epoch=city.epoch;
  if city.buses.is_none(){
   let Some(permit)=self.cache.reserve_temporary_cpu(headers())else{self.cold_wait=true;return Ok(None)};
   let Some(stage)=self.cache.reserve_temporary_cpu(bus::assets::SERVICE_COLD)else{self.cold_wait=true;return Ok(None)};
   let staging=sop_world::bus_service::Preparation::new(&self.cache,stage)?;
   let work=bus::Work::Service(bus::assets::ServiceWork{models,graph:city.roads.drive.identity(),budget:city.graph.clone(),staging,previous:self.buses.catalogue.clone()});
   return Ok(Some((self.bus_key(epoch,Purpose::Service)?,permit,work)));
  }
  let owner=city.buses.as_mut().expect("actual bus policy");
  let Some(caption_header)=self.cache.reserve_temporary_cpu(headers())else{self.cold_wait=true;return Ok(None)};
  if let Some(work)=owner.owner.caption_work(&self.cache)?{
   let permit=caption_header;
   return Ok(Some((self.bus_key(epoch,Purpose::Caption)?,permit,bus::Work::Caption(work))));
  }
  drop(caption_header);
  // This work only decodes immutable model bytes under its own CPU loan.
  // RAF has just submitted a picture Flight when source_job is called; gating
  // CPU caption work on that fresh ACK would starve the first constructor.
  if !self.actor_frame.as_ref().is_none_or(|f|f.done.load(Ordering::Acquire)){return Ok(None);}
  // Initial Source selection has priority over optional stop art; its pending
  // caption can progress without waiting for any gameplay draw.
  if owner.owner.initial_left>0{return Ok(None);}
  if candidate{return Ok(None);}
  if self.buses.bank.is_none(){
   let Some(permit)=self.cache.reserve_temporary_cpu(bus::assets::BANK_COLD+headers())else{self.cold_wait=true;return Ok(None)};
   let service=owner.owner.assets.service.clone();
   return Ok(Some((self.bus_key(epoch,Purpose::Bank)?,permit,bus::Work::Bank{service})));
  }
  let bank=self.buses.bank.as_ref().expect("real stop bank");
  if bank.picture.is_none(){
   let quote=r.stop_sign_preparation_bytes(&bank.payload.template)?;
   let Some(permit)=self.cache.reserve_temporary_cpu(quote.candidate_cpu+headers()+2*sop_render::shadow_quality::SHADER_CPU_BYTES)else{self.cold_wait=true;return Ok(None)};
   let Some(cpu)=self.cache.reserve_temporary_cpu(quote.candidate_cpu)else{self.cold_wait=true;return Ok(None)};
   let gpu=self.cache.reserve_temporary_gpu(0).context("stop picture same Cache identity")?;
   let total=quote.resident_gpu.checked_add(quote.initial_queue_gpu).and_then(|n|n.checked_add(quote.recurring_queue_gpu)).context("stop complete current/candidate/Queue quote")?;
   let Some(upload)=ActorUpload::try_new(&self.cache,r,total.try_into()?)else{self.cold_wait=true;return Ok(None)};
   let request=r.request_stop_signs(&bank.payload.template)?;
   return Ok(Some((self.bus_key(epoch,Purpose::Picture)?,permit,bus::Work::Picture{request:Box::new(request),upload,retained:bus::PictureCredit{cpu,gpu}})));
  }
  let Some(image_header)=self.cache.reserve_temporary_cpu(headers())else{return Ok(None)};
  if let Some(signs)=owner.signs.as_mut()&&let Some(work)=signs.work(&self.cache)?{
   let permit=image_header;
   return Ok(Some((self.bus_key(epoch,Purpose::Image)?,permit,bus::Work::Image(work))));
  }
  Ok(None)
 }
 pub(crate) fn upload_bus_captions(&mut self,r:&mut sop_render::Renderer)->Result<()>{
  if self.active.is_some()||!self.actor_frame_ready(){return Ok(());}
  let Some(city)=self.arrival.as_ref().map(|a|&a.city).or(self.traffic.as_ref())else{return Ok(())};
  let Some(bus)=&city.buses else{return Ok(())};
  // Adopted pictures may all be ready while the first pending constructor
  // still owns a decoded caption. Only the live pool's actual upload work
  // decides this turn; an empty adopted-record list is not that proof.
  // Never create an empty Flight: it would make the next scheduler poll wait
  // on a new picture even though no decoded caption can be uploaded yet.
  if !bus.owner.pool.has_uploads(r,&bus.owner.assets.models)?{return Ok(());}
  ensure!(self.buses.caption_gpu.as_ref().is_some_and(|c|c.bytes()==CAPTION_QUEUE),"actual scheduled caption recurring Queue loan");
  // Keep the critical credit_ready gate above Flight allocation. The independent
  // source job continues while this actual Queue callback holds gameplay.
  let flight=actor::Flight::new(&self.cache,&self.actor_frame_cpu)?;
  let uploaded=bus.owner.pool.upload_turn(r,&bus.owner.assets.models)?;
  if uploaded>0{actor::Flight::submit(&flight,&r.queue);self.actor_frame=Some(flight);}
  Ok(())
 }
 pub(super) fn finish_bus(&mut self,key:BusKey,result:Result<bus::Finished>,mut permit:TemporaryCpu,cancelled:bool,r:Option<&mut sop_render::Renderer>)->Result<()>{
  let current=self.buses.pending==Some(key);if current{self.buses.pending=None;}
  // Exact linear completion clears its own pending pool key even after cancel.
  let candidate=self.arrival.as_ref().is_some_and(|a|a.epoch()==key.epoch);
  let shared_pool=self.traffic.as_ref().and_then(|c|c.buses.as_ref()).map(|b|b.owner.pool.clone());
  let mut target=self.arrival.as_mut().filter(|a|a.epoch()==key.epoch).map(|a|&mut a.city).or_else(||self.traffic.as_mut().filter(|c|c.epoch==key.epoch));
  if let Ok(bus::Finished::Caption(c))=result{
   // A cancelled candidate can have borrowed the current pool's SAME canonical
   // route key. Acknowledge it even after that candidate disappears, otherwise
   // a still-live current lease would remain marked pending forever.
   let completed=if let Some(bus)=target.as_deref_mut().and_then(|city|city.buses.as_mut()){bus.owner.caption_complete(c).map(|_|())}
    else if let Some(mut pool)=shared_pool{pool.complete(c).map(|_|())}else{Ok(())};
   if !cancelled{completed?;}return Ok(());
  }
  let Some(city)=target else{drop(result);return Ok(())};
  if let Ok(bus::Finished::Image(c))=result{if let Some(signs)=city.buses.as_mut().and_then(|b|b.signs.as_mut())&&let Err(error)=signs.complete(c)&&!cancelled{return Err(error);}return Ok(());}
  if cancelled||!current{drop(result);return Ok(());}
  match result{
   Ok(bus::Finished::Service(payload))=>{
    ensure!(city.buses.is_none(),"scheduled bus single City publication");
    let prepared=payload.prepared.clone();let pool=shared_pool;
    city.runtime.traffic.prepare_buses(&city.roads.drive)?;
    city.buses=Some(bus::State::publish(payload,&self.cache,&city.roads.drive,key.epoch,pool)?);
    if self.buses.catalogue.is_none(){self.buses.catalogue=Some(prepared);}
    if !candidate&&let Some(bank)=&self.buses.bank{city.buses.as_mut().unwrap().attach_bank(bank);}
   }
   Ok(bus::Finished::Bank(payload))=>{
    ensure!(self.buses.bank.is_none(),"one complete source stop bank");let bytes=payload.bytes();permit.shrink_to(bytes)?;
    self.buses.bank=Some(bus::Bank{payload,cpu:Arc::new(permit),picture:None});
    city.buses.as_mut().context("same stop City")?.attach_bank(self.buses.bank.as_ref().unwrap());return Ok(());
   }
   Ok(bus::Finished::Picture{ready,mut upload,mut retained})=>{
    let r=r.context("stop picture actual renderer")?;let bank=self.buses.bank.as_mut().context("actual same stop bank")?;
    let quote=r.stop_sign_preparation_bytes(&bank.payload.template)?;
    let transfer=retained.gpu.prepare_transfer(upload.gpu_credit()?,(quote.resident_gpu+quote.recurring_queue_gpu).try_into()?)?;
    r.install_stop_signs(*ready,&bank.payload.template)?;transfer.publish();drop(upload);
    retained.cpu.shrink_to(r.retained_stop_sign_cpu_bytes())?;bank.picture=Some(retained);
   }
   Ok(_)=>unreachable!(),
   Err(error) if !candidate && matches!(key.purpose, Purpose::Service) => {
    return Err(error.context("Required scheduled bus catalogue failed during arrival"));
   }
   Err(error)=>{if candidate{self.arrival_error=Some(format!("scheduled bus: {error:#}"));}else{self.buses.error=Some(format!("{error:#}"));}}
  }Ok(())
 }
 pub(crate) fn bus_scene_published(&mut self){
  if let Some(bus)=self.traffic.as_mut().and_then(|c|c.buses.as_mut())&&let Some(bank)=&self.buses.bank{bus.attach_bank(bank);}
 }
}
