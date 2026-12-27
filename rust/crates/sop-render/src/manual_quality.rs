//! Finite Native manual-preset GPU transaction over the installed Source owners.
//! No assets, scene, camera or actor picture is copied. All checks precede the
//! first synchronous swap; the caller owns old/candidate/Queue loans throughout.
use crate::{Renderer, antialiasing, shadow_quality, texture_filtering};
use crate::source_scene::{ReadySourceTarget, SourceExtent};
use anyhow::{Result, ensure};
use std::mem::size_of;

/// Installed post uniforms/noise and river-owner attachments/camera only.
/// Per-extent bloom/AO/wet-mirror targets stay exclusively in TargetQuote;
/// mapped-water's independent river sink stays with its unchanged family owner.
pub fn auxiliary_quote(samples:u32,post:bool,ambient:bool,river:bool)->Result<usize>{
    ensure!(!ambient||post,"ambient owner needs actual post");
    Ok(usize::try_from(if post{crate::source_post::GLOW_GPU_BYTES+if ambient{crate::source_post::AMBIENT_GPU_BYTES}else{0}}else{0}
        +if river{crate::source_river_mirror::owner_texture_bytes(samples)?+crate::source_river_mirror::CAMERA_BYTES}else{0})?)
}

#[derive(Clone,Copy)]
pub struct Request {
    pub samples: antialiasing::Choice,
    pub extent: SourceExtent,
    pub shadows: shadow_quality::Quality,
    pub filtering: texture_filtering::Filtering,
    pub ambient: bool,
    pub post:bool,
}
impl Request {
    fn attachments(self)->antialiasing::Configuration {
        antialiasing::Configuration{choice:self.samples,extent:self.extent,soft:self.shadows.soft,post:self.post,ambient:self.ambient}
    }
}
#[derive(Clone,Copy)]
pub struct Invoice {
    pub attachments: antialiasing::Invoice,
    pub cpu_bytes: usize,
    pub shadow_gpu_bytes: usize,
    pub auxiliary_gpu_bytes: usize,
    pub retained_auxiliary_gpu_bytes:usize,
}
pub struct Candidate {
    attachments: antialiasing::Candidate,
    maps: shadow_quality::PreparedShadowMaps,
    filtering: Option<texture_filtering::Candidate>,
}
impl Candidate {
    pub fn target(&self)->&ReadySourceTarget {self.attachments.target()}
    pub fn retained_auxiliary_gpu_bytes(&self)->Result<usize>{self.attachments.retained_auxiliary_gpu_bytes()}
}
impl Renderer {
    pub fn retained_manual_auxiliary_gpu_bytes(&self)->Result<usize>{
        Ok(usize::try_from(self.retained_source_post_buffer_bytes()+self.retained_source_post_texture_bytes()
            +self.source_river_mirror_status().map_or(0,|r|r.camera_bytes+r.texture_bytes))?)
    }
    pub fn manual_quality_invoice(&self,q:Request)->Result<Invoice>{
        let attachments=self.quality_antialiasing_invoice(q.attachments())?;
        let cpu_bytes=attachments.cpu_bytes
            .checked_add(self.quality_shadow_maps_cpu_bytes(q.shadows)?)
            .and_then(|b|b.checked_add(size_of::<Candidate>()+size_of::<Invoice>()))
            .and_then(|b|b.checked_add(self.texture_filtering_invoice(q.filtering).ok()?.cpu_bytes))
            .ok_or_else(||anyhow::anyhow!("complete manual Quality CPU invoice"))?;
        Ok(Invoice{attachments,cpu_bytes,shadow_gpu_bytes:usize::try_from(self.shadow_replacement_bytes(q.shadows)?)?,
            retained_auxiliary_gpu_bytes:auxiliary_quote(q.samples.physical_samples(),self.source_post_ready()||q.post||q.ambient,self.source_post_ambient_ready()||q.ambient,self.source_river_mirror_installed())?,
            auxiliary_gpu_bytes:attachments.auxiliary_gpu_bytes.checked_add(attachments.queue_bytes).ok_or_else(||anyhow::anyhow!("manual Quality Queue invoice"))?})
    }
    pub async fn prepare_manual_quality(
        &self,q:Request,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
        cpu:&sop_world::streaming::TemporaryCpu,gpu:&sop_world::streaming::TemporaryGpu,
        ahead:Option<&antialiasing::Ahead>,
    )->Result<Candidate>{
        let bill=self.manual_quality_invoice(q)?;
        ensure!(cache.owns_temporary_cpu(cpu)&&cpu.bytes()>=bill.cpu_bytes
            &&cache.owns_temporary_gpu(gpu)&&gpu.bytes()>=bill.auxiliary_gpu_bytes,"same-cache complete manual Quality candidate");
        let maps=self.prepare_quality_shadow_maps(q.shadows,cache,cpu).await?;
        let filtering=self.prepare_texture_filtering(q.filtering,cache,cpu).await?;
        let attachments=self.prepare_quality_antialiasing(q.attachments(),bill.attachments,cache,cpu,gpu,ahead).await?;
        Ok(Candidate{attachments,maps,filtering})
    }
    pub fn check_manual_quality(&self,ready:&Candidate)->Result<()> {
        self.check_antialiasing(&ready.attachments)?;
        self.check_shadow_maps(&ready.maps)?;
        if let Some(filtering)=&ready.filtering{filtering.check(self)?;}
        Ok(())
    }
    /// Only after check_manual_quality and the host's epoch/target/loan checks.
    pub fn publish_manual_quality(&mut self,ready:Candidate)->Result<ReadySourceTarget>{
        self.check_manual_quality(&ready)?;
        let Candidate{attachments,maps,filtering}=ready;
        let target=self.publish_checked_antialiasing(attachments);
        if let Some(filtering)=filtering{filtering.publish(self);}
        self.publish_checked_shadow_maps(maps);
        Ok(target)
    }
}
