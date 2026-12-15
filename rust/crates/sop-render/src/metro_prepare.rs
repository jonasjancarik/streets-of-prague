//! Owned cold context for the two existing Metro picture families.
//! It carries the actual device/scene/layout owners across IO without retaining
//! a Renderer or browser game borrow. Installation still checks the live owner.
use crate::{Renderer,source_scene::SourceProfile};
use anyhow::{Context,Result};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct Scene {
    pub token:Arc<()>,
    pub profile:SourceProfile,
    pub samples:u32,
}
pub(crate) struct Preparation {
    pub adapter:wgpu::Adapter,
    pub device:wgpu::Device,
    pub queue:wgpu::Queue,
    pub loss:crate::device_loss::DeviceLossState,
    pub lighting:Arc<()>,
    pub renderer:Arc<()>,
    pub generation:u64,
    pub scene:Option<Scene>,
    pub shared:Option<wgpu::BindGroupLayout>,
    pub camera:wgpu::BindGroupLayout,
    pub format:wgpu::TextureFormat,
    pub filtering:crate::texture_filtering::Filtering,
    pub shadows:crate::shadow_quality::Quality,
}
impl Preparation {
    pub fn new(r:&Renderer)->Result<Self>{
        r.device_loss.poll_and_check(&r.device,&r.lighting_owner)?;
        let scene=if let Some(s)=&r.source_scene{
            r.check_source_owner(s)?;
            Some(Scene{token:s.city_token().clone(),profile:s.profile(),samples:s.sample_count()})
        }else{None};
        let shared=scene.as_ref().map(|s|{
            Ok::<_,anyhow::Error>(if s.profile==SourceProfile::BaseLightingAtmosphereNoPost{
                r.shared_atmosphere.as_ref().context("Metro actual atmosphere layout")?.layout.clone()
            }else{
                r.shared_lighting.as_ref().context("Metro actual lighting layout")?.layout().clone()
            })
        }).transpose()?;
        Ok(Self{adapter:r.adapter.clone(),device:r.device.clone(),queue:r.queue.clone(),loss:r.device_loss.clone(),lighting:r.lighting_owner.clone(),renderer:r.hatch_owner.clone(),generation:r.source_generation,scene,shared,camera:r.camera_layout.clone(),format:r.format,filtering:r.texture_filtering,shadows:r.shadow_quality()})
    }
    pub async fn acknowledged(&self,submission:wgpu::SubmissionIndex,label:&str)->Result<()>{
        crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.loss,&self.lighting,std::time::Duration::from_secs(30),label).await
    }
}
