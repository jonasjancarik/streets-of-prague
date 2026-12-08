//! Finite owned Native preparation. Only immutable recipes/layouts and two
//! explicitly quoted uniform buffers cross to the worker. Live pixels/atlases
//! are bound after checking the actual installed owners on the event thread.
use super::*;
use crate::{manual_quality, shadow_quality};
use std::time::Duration;

pub struct OwnedPreparation {
    device:wgpu::Device,queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,
    owner:Arc<()>,scene:Arc<()>,atmosphere:Arc<()>,generation:u64,from:u32,from_soft:bool,
    request:manual_quality::Request,recipes:Vec<Pipeline>,
    volume_key:Option<wgpu::RenderPipeline>,post_key:Option<Arc<()>>,river_key:Option<wgpu::Buffer>,mirror_key:Option<Arc<()>>,
    post:crate::source_post::Preparation,target:crate::source_scene::TargetPreparation,
    volume:Option<crate::local_mist::DepthPreparation>,river:Option<crate::source_river_mirror::AaPreparation>,
    probe:Option<crate::car_probe::FilterPipelines>,previous:shadow_quality::Quality,close_allocated:bool,close_available:bool,
}
/// In addition to the existing complete manual invoice: every cloned recipe
/// may outlive its installed wrapper, so its immutable allocation is prepaid.
#[derive(Clone,Copy)]
pub struct OwnedInvoice {pub quality:manual_quality::Invoice,pub cpu_bytes:usize,pub borrowed_gpu_bytes:usize,pub retired_shadow_gpu_bytes:usize,pub retired_auxiliary_gpu_bytes:usize}
pub struct OwnedPrepared {base:OwnedPreparation,rows:Vec<Row>,post:Option<crate::source_post::ReadyPost>,volume:Option<crate::local_mist::AaDepth>,river:Option<crate::source_river_mirror::ReadyRiver>,probe:Option<crate::car_probe::FilterPipelines>,target:crate::source_scene::PreparedTarget,maps:shadow_quality::RawMaps}
/// Final bindings refer to the current accepted images. The host retains all
/// current loans and excludes graphics/map/resize publication until this ACK.
pub struct OwnedAcknowledgement {candidate:Candidate,maps:shadow_quality::PreparedShadowMaps,device:wgpu::Device,queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,owner:Arc<()>,submission:wgpu::SubmissionIndex,validation:std::pin::Pin<Box<dyn std::future::Future<Output=Option<wgpu::Error>>+Send>>,oom:std::pin::Pin<Box<dyn std::future::Future<Output=Option<wgpu::Error>>+Send>>}
pub struct OwnedCandidate {pub(crate) attachments:Candidate,pub(crate) maps:shadow_quality::PreparedShadowMaps}
/// Only replaced GPU owners. Native keeps the old target and exact split
/// credits beside this bundle until this post-publication Queue fence completes.
pub struct OwnedRetirement {_aa:RetiredAa,_maps:shadow_quality::RetiredMaps,device:wgpu::Device,queue:wgpu::Queue,loss:crate::device_loss::DeviceLossState,owner:Arc<()>,submission:Option<wgpu::SubmissionIndex>}
impl OwnedRetirement {
    pub async fn acknowledge(self)->Result<()>{let submission=self.submission.clone().context("Auto publication device retired before old-frame fence")?;if let Err(error)=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.loss,&self.owner,Duration::from_secs(30),"Auto replaced current-frame owners").await{self.device.destroy();return Err(error);}Ok(())}
}
pub struct OwnedPublication<'a>{renderer:&'a mut Renderer,ready:OwnedCandidate}
impl OwnedPublication<'_>{
    /// No await or fallible owner check remains after credits have been split.
    pub fn publish(self)->(ReadySourceTarget,OwnedRetirement){
        let r=self.renderer;let(target,aa)=r.retain_checked_antialiasing(self.ready.attachments);let maps=r.retain_owned_shadow_maps(self.ready.maps);
        // All old draws precede this actual Queue submission. Lost-device
        // cleanup destroys resources before either retired receipt may refund.
        let submission=match std::panic::catch_unwind(std::panic::AssertUnwindSafe(||r.queue.submit([]))){Ok(index)=>Some(index),Err(_)=>{r.device.destroy();None}};
        (target,OwnedRetirement{_aa:aa,_maps:maps,device:r.device.clone(),queue:r.queue.clone(),loss:r.device_loss.clone(),owner:r.lighting_owner.clone(),submission})
    }
}
impl OwnedCandidate {pub fn target(&self)->&ReadySourceTarget{self.attachments.target()}pub fn retained_auxiliary_gpu_bytes(&self)->Result<usize>{self.attachments.retained_auxiliary_gpu_bytes()}}
impl Renderer {
    pub fn owned_quality_invoice(&self,q:manual_quality::Request)->Result<OwnedInvoice>{
        ensure!(self.shadow_resources().inputs==shadow_quality::Inputs::Active,"Native owned Quality requires active shadow inputs");
        ensure!(q.filtering==self.texture_filtering(),"Auto preserves installed Source anisotropy");
        let quality=self.manual_quality_invoice(q)?;
        let mut count=0usize;self.visit(&mut |p|{if p.is_world(){count+=1;}});
        let snapshots=size_of::<OwnedPreparation>()+size_of::<OwnedPrepared>()+size_of::<OwnedAcknowledgement>()+size_of::<OwnedCandidate>()+size_of::<OwnedRetirement>()+size_of::<OwnedPublication<'static>>() +size_of::<RetiredAa>()+size_of::<shadow_quality::RetiredMaps>()
            +size_of::<crate::source_post::Preparation>()+size_of::<crate::source_scene::TargetPreparation>()+size_of::<crate::source_scene::PreparedTarget>()
            +size_of::<crate::local_mist::DepthPreparation>()+size_of::<crate::source_river_mirror::AaPreparation>()
            +2*1024+count*(size_of::<Pipeline>()+crate::antialiasing::RECIPE_ALLOCATION_BYTES)
            +crate::antialiasing::RECIPE_ALLOCATION_BYTES;
        let borrowed_gpu_bytes=48usize.checked_add(if self.source_river.is_some(){crate::source_river_mirror::CAMERA_BYTES as usize}else{0}).context("Auto uniform owner quote")?;
        let retired_shadow_gpu_bytes=self.shadow_retirement_bytes(q.shadows)?;
        let retired_auxiliary_gpu_bytes=self.retained_manual_auxiliary_gpu_bytes()?.checked_sub(if self.source_river.is_some(){crate::source_river_mirror::CAMERA_BYTES as usize}else{0}).context("actual shared river camera owner")?;
        Ok(OwnedInvoice{quality,retired_shadow_gpu_bytes,retired_auxiliary_gpu_bytes,cpu_bytes:quality.cpu_bytes.checked_add(snapshots).context("owned Auto preparation CPU quote")?,borrowed_gpu_bytes})
    }
    pub fn owned_quality_preparation<T>(&self,q:manual_quality::Request,cache:&sop_world::streaming::Cache<T>,cpu:&sop_world::streaming::TemporaryCpu,gpu:&sop_world::streaming::TemporaryGpu,borrowed:&sop_world::streaming::TemporaryGpu)->Result<OwnedPreparation>{
        let invoice=self.owned_quality_invoice(q)?;
        ensure!(cache.owns_temporary_cpu(cpu)&&cpu.bytes()>=invoice.cpu_bytes&&cache.owns_temporary_gpu(gpu)&&gpu.bytes()>=invoice.quality.auxiliary_gpu_bytes&&cache.owns_temporary_gpu(borrowed)&&borrowed.bytes()>=invoice.borrowed_gpu_bytes,"same-cache owned Auto snapshot credit");
        let scene=self.source_scene().context("Auto current Source scene")?;
        let mut count=0;self.visit(&mut |p|{if p.is_world(){count+=1;}});
        let mut recipes=Vec::new();recipes.try_reserve_exact(count)?;ensure!(recipes.capacity()==count,"owned recipe capacity exceeds quote");
        self.visit(&mut |p|{if p.is_world(){recipes.push(p.clone());}});
        let target=crate::source_scene::TargetPreparation::new(self,scene)?;
        let river=self.river_aa_preparation()?;
        ensure!(usize::try_from(target.borrowed_gpu_bytes()+river.as_ref().map_or(0,|r|r.borrowed_gpu_bytes()))?==invoice.borrowed_gpu_bytes,"actual Auto borrowed uniform quote");
        let a=self.shared_atmosphere.as_ref().context("Auto current atmosphere")?;
        Ok(OwnedPreparation{device:self.device.clone(),queue:self.queue.clone(),loss:self.device_loss.clone(),owner:self.lighting_owner.clone(),scene:scene.city_token().clone(),atmosphere:a.token.clone(),generation:self.source_generation,from:scene.sample_count(),from_soft:self.shadow_quality.soft,
            request:q,recipes,volume_key:self.precipitation.as_ref().and_then(|p|p.volume.as_ref()).map(|p|p.aa_key()),post_key:self.source_post.as_ref().map(|p|p.aa_key().clone()),river_key:self.source_river.as_ref().map(|p|p.aa_key().clone()),mirror_key:self.source_mirror.as_ref().map(|p|p.aa_key().clone()),
            post:crate::source_post::Preparation::new(self)?,target,volume:self.precipitation.as_ref().and_then(|p|p.volume.as_ref()).map(|p|crate::local_mist::DepthPreparation::new(p,self)).transpose()?,river,
            probe:(q.shadows.soft!=self.shadow_quality.soft).then(||self.car_probe.as_ref().map(|p|p.pipelines.clone())).flatten(),previous:self.shadow_quality,close_allocated:a.lamps.close.allocated(),close_available:a.lamps.close.available})
    }
    pub fn check_owned_quality(&self,ready:&OwnedCandidate)->Result<()>{self.check_antialiasing(&ready.attachments)?;self.check_shadow_maps(&ready.maps)}
    pub fn owned_quality_publication(&mut self,ready:OwnedCandidate)->Result<OwnedPublication<'_>>{self.check_owned_quality(&ready)?;Ok(OwnedPublication{renderer:self,ready})}

}
impl OwnedPreparation {
    pub async fn prepare(self,cancel:&std::sync::atomic::AtomicBool)->Result<OwnedPrepared>{
        let check=||->Result<()>{ensure!(!cancel.load(std::sync::atomic::Ordering::Acquire),"owned quality preparation cancelled");self.loss.check_owner(&self.owner)};
        check()?;
        let oom=self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);let validation=self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let staged=async{
            let to=self.request.samples.physical_samples();let soft=self.request.shadows.soft;
            let mut rows:Vec<Row>=Vec::new();rows.try_reserve_exact(self.recipes.len())?;ensure!(rows.capacity()==self.recipes.len(),"owned prepared pipeline capacity");
            for p in &self.recipes{check()?;if p.is_depth_reader()||rows.iter().any(|r|p.same_raw(&r.old)){continue;}let new=if soft==self.from_soft{p.prepare_samples(&self.device,to)?.context("Source colour recipe absent")?}else{p.prepare_filter(&self.device,to,soft)?};rows.push(Row{old:p.raw_clone(),new});}
            check()?;
            let volume=self.volume.as_ref().map(|p|p.prepare(to,soft)).transpose()?;
            let probe=self.probe.as_ref().map(|p|p.prepare_owned(&self.device,&self.recipes,soft)).transpose()?;
            check()?;
            let post=self.post.quality(to,self.request.post,self.request.ambient).await?;
            let river=self.river.as_ref().map(|p|p.prepare(&self.device,to)).transpose()?;
            check()?;
            let target=self.target.prepare(self.request.extent,to,post.as_ref(),volume.as_ref().map(|v|&v.layout)).await?;
            check()?;
            let maps=shadow_quality::RawMaps::new(&self.device,self.previous,self.request.shadows,self.close_allocated,self.close_available)?;
            let mut encoder=self.device.create_command_encoder(&Default::default());maps.clear(&mut encoder);let submission=self.queue.submit([encoder.finish()]);
            Ok::<_,anyhow::Error>((rows,volume,probe,post,river,target,maps,submission))
        }.await;
        // Even a refused constructor may have issued Queue writes. Fence that
        // actual Queue before any captured owner/loan can be dropped.
        let submission=staged.as_ref().map(|s|s.7.clone()).unwrap_or_else(|_|self.queue.submit([]));
        let validation=validation.pop();let oom=oom.pop();
        let ack=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.loss,&self.owner,Duration::from_secs(30),"owned Auto preparation").await;
        let validation=validation.await;let oom=oom.await;
        if let Err(error)=ack{self.device.destroy();return Err(error);}
        ensure!(validation.is_none()&&oom.is_none(),"owned Auto preparation {validation:?} {oom:?}");
        check()?;
        let(rows,volume,probe,post,river,target,maps,_)=staged?;
        Ok(OwnedPrepared{base:self,rows,post,volume,river,probe,target,maps})
    }
}
impl OwnedPrepared {
    pub fn finish(self,r:&Renderer)->Result<OwnedAcknowledgement>{
        let Self{base,rows,post,volume,river,probe,target,maps}=self;
        ensure!(Arc::ptr_eq(&base.owner,&r.lighting_owner)&&Arc::ptr_eq(&base.atmosphere,&r.shared_atmosphere.as_ref().context("Auto atmosphere retired")?.token)&&base.previous==r.shadow_quality,"Auto atmosphere changed during preparation");
        let oom=r.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);let validation=r.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let staged=(||->Result<_>{
        let target=target.finish(r)?;
        let candidate=Candidate{owner:base.owner.clone(),scene:base.scene,generation:base.generation,from:base.from,to:base.request.samples.physical_samples(),from_soft:base.from_soft,soft:base.request.shadows.soft,probe,rows,volume_key:base.volume_key,post_key:base.post_key,river_key:base.river_key,mirror_key:base.mirror_key,post,volume,river,target};
        r.check_antialiasing(&candidate)?;
        let maps=r.finish_quality_maps(maps)?;
        Ok((candidate,maps))
        })();
        let validation=validation.pop();let oom=oom.pop();
        ensure!(std::mem::size_of_val(&validation)<=1024&&std::mem::size_of_val(&oom)<=1024,"bounded current-bind error-scope futures");
        let (candidate,maps)=staged?;
        // Final current-image binding commands are fenced with the current
        // actual draw Queue; no stale texture owner is borrowed by the worker.
        let submission=r.queue.submit([]);
        Ok(OwnedAcknowledgement{candidate,maps,device:base.device,queue:base.queue,loss:base.loss,owner:base.owner,submission,validation:Box::pin(validation),oom:Box::pin(oom)})
    }
}
impl OwnedAcknowledgement {
    pub async fn acknowledge(self)->Result<OwnedCandidate>{
        if let Err(error)=crate::gpu_ready::wait(&self.device,&self.queue,self.submission,&self.loss,&self.owner,Duration::from_secs(30),"Auto current-image bindings").await{self.device.destroy();return Err(error);}
        let validation=self.validation.await;let oom=self.oom.await;ensure!(validation.is_none()&&oom.is_none(),"Auto final bindings {validation:?} {oom:?}");
        Ok(OwnedCandidate{attachments:self.candidate,maps:self.maps})
    }
}
