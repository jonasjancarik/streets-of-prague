//! Immutable Source graphics.ts shadow request, cold and staged live preparation.
//! No preference owner, clock, actor or per-frame manager.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Quality {
    pub sun_size: u32,
    pub sun_blur: f32,
    pub sun_every_frame: bool,
    pub lamp_size: u32,
    pub lamp_level: u8,
    pub soft: bool,
}
impl Default for Quality {
    fn default() -> Self {
        Self {
            sun_size: 2048,
            sun_blur: 1.,
            sun_every_frame: false,
            lamp_size: 2048,
            lamp_level: 2,
            soft: false,
        }
    }
}
impl Quality {
    pub fn validate(self) -> Result<()> {
        ensure!(
            matches!(self.sun_size, 512 | 1024 | 2048 | 4096 | 8192)
                && matches!(self.lamp_size, 1024 | 2048)
                && self.lamp_level <= 3
                && self.sun_blur.is_finite()
                && (0. ..=8.).contains(&self.sun_blur),
            "Source shadow size/radius request unsupported"
        );
        Ok(())
    }
    pub const fn sun_texture_bytes(self) -> u64 {
        self.sun_size as u64 * self.sun_size as u64 * 4
    }
    pub const fn lamp_texture_bytes(self) -> u64 {
        lamp_texture_bytes(self.lamp_size)
    }
    pub const fn close_texture_bytes(self)->u64{crate::lamp_shadows::close::texture_bytes(self.lamp_level>=3)}
    pub fn gpu_allowance_bytes(self) -> u64 {
        crate::sun_shadows::GPU_ALLOWANCE_BYTES - crate::sun_shadows::TEXTURE_BYTES
            + self.sun_texture_bytes()
            + crate::lamp_shadows::GPU_ALLOWANCE_BYTES -crate::lamp_shadows::close::ATLAS_BYTES+self.close_texture_bytes()
            - crate::street_lamps::MAP_BYTES
            + self.lamp_texture_bytes()
            + crate::street_lamps::lighting_reserve(self.lamp_size)
    }
}
pub const fn lamp_texture_bytes(size: u32) -> u64 {
    (2 * size as u64 * size as u64
        + (size as u64 / 4) * (size as u64 / 4)
        + size as u64 * (size as u64 / 2))
        * 8
}
/// Bounded cold parse/entry-point inspection plus source/candidate strings.
/// Native and browser prepare both compile-time filter specializations; GLES
/// aliases the same depth view at a raw-only binding. No retained pixel data or extra texture/buffer resource.
pub const SHADER_CPU_BYTES: usize = 512 * 1024;
pub(crate) const MAX_SOURCE_BYTES:usize=soft::MAX_SOURCE_BYTES;
/// Extra same-view binding metadata; no image/texel/Queue allocation.
pub const PORTABLE_BINDING_CPU_BYTES:usize=portable::RETAINED_CPU_BYTES;
mod soft;
#[cfg(all(test, target_os = "windows"))]
mod filter_tests;
pub(crate) mod portable;
mod resources;
pub use resources::{Inputs,Resources};
mod maps;
mod filter;
pub use maps::{Prepared as PreparedShadowMaps,Publication as ShadowPublication,unacknowledged};
pub(crate) use soft::adapt_for_device;
#[cfg(test)]
pub(crate) use soft::adapt;
pub(crate) use soft::declare;
pub(crate) use soft::OVERRIDE as FILTER_OVERRIDE;
pub(crate) fn validate_filter_backend(backend:wgpu::Backend,soft:bool)->Result<()>{ensure!(!soft||matches!(backend,wgpu::Backend::Vulkan|wgpu::Backend::Metal|wgpu::Backend::Dx12|wgpu::Backend::Gl|wgpu::Backend::BrowserWebGpu),"Source soft shadows require an actual rendering backend");Ok(())}
impl crate::Renderer {
    /// Before dependent Source kits: the same request is retained on this owner
    /// for all subsequent shader preparations and renderer-only recovery.
    pub fn configure_shadow_quality(&mut self, quality: Quality) -> Result<()> {
        quality.validate()?;
        validate_filter_backend(self.device.adapter_info().backend,quality.soft)?;
        if portable::needed(&self.device){portable::limits(&self.device.limits())?;}
        ensure!(
            self.shared_atmosphere.is_none() && self.source_scene.is_none(),
            "shadow filter must be selected before preparing Source material kits"
        );
        self.shadow_quality = quality;
        Ok(())
    }
    /// Cold-only declaration. Live changes use the same paid map transaction.
    pub fn configure_shadow_inputs(&mut self,inputs:Inputs)->Result<()>{
        ensure!(self.shared_atmosphere.is_none()&&self.source_scene.is_none(),"shadow inputs must be selected before Source preparation");
        self.shadow_inputs=inputs;Ok(())
    }
    pub fn shadow_resources(&self)->Resources{Resources{quality:self.shadow_quality,inputs:self.shadow_inputs}}
    pub fn shadow_quality(&self) -> Quality {
        self.shadow_quality
    }
}

#[cfg(test)]
mod resource_tests{
 #[test]
 fn inactive_posed_lamp_atlas_keeps_real_d2_binding_and_exact_level3_invoice(){
  #[cfg(not(target_arch="wasm32"))]
  {assert!(super::validate_filter_backend(wgpu::Backend::Gl,false).is_ok());assert!(super::validate_filter_backend(wgpu::Backend::Gl,true).is_ok());
   let mut limits=wgpu::Limits::downlevel_webgl2_defaults();assert!(super::portable::limits(&limits).is_ok());limits.max_sampled_textures_per_shader_stage=15;assert!(super::portable::limits(&limits).is_err());for backend in [wgpu::Backend::Vulkan,wgpu::Backend::Metal,wgpu::Backend::Dx12]{assert!(super::validate_filter_backend(backend,true).is_ok());}}
  // Actual assembled Source receiver: split only the image binding, never its
  // coordinates/LOD/filter math, and keep repeated creation idempotent.
  let source=crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World).unwrap();
  let source=super::soft::adapt(source.into(),true).unwrap();
  let limits=wgpu::Limits::downlevel_webgl2_defaults();
  let raw=super::portable::adapt_source(source,&limits).unwrap();
  assert!(raw.contains("textureLoad(source_sun_raw_depth,"));
  assert!(!raw.contains("textureLoad(source_sun_depth,"));
  assert_eq!(raw.matches("@group(3) @binding(19) var source_sun_raw_depth:texture_depth_2d;").count(),1);
  assert!(raw.contains("@group(3) @binding(14) var source_sun_sampler:sampler_comparison;"));
  let again=super::portable::adapt_source(raw.clone(),&limits).unwrap();assert_eq!(raw,again);
  use crate::lamp_shadows::close;let mut q=super::Quality::default();
  let off=close::extent(false);assert_eq!([off.width,off.height,off.depth_or_array_layers],[1,1,1]);
  let full=close::extent(true);assert_eq!([full.width,full.height,full.depth_or_array_layers],[6144,2048,1]);
  assert_eq!(close::texture_bytes(false),u64::from(off.width)*u64::from(off.height)*u64::from(off.depth_or_array_layers)*4);assert_eq!(close::texture_bytes(true),50_331_648);
  let baseline=q.gpu_allowance_bytes();assert_eq!(q.close_texture_bytes(),4);for level in 0..3{q.lamp_level=level;assert_eq!(q.close_texture_bytes(),4);assert_eq!(q.gpu_allowance_bytes(),baseline);}
  q.lamp_level=3;assert_eq!(q.close_texture_bytes(),50_331_648);assert_eq!(q.gpu_allowance_bytes()-baseline,50_331_644);assert_eq!(q.sun_size,2048);assert_eq!(q.lamp_size,2048);
  let lookup=include_str!("street_lamps/lookup.wgsl");assert!(lookup.contains("var lamp_close:texture_depth_2d;"),"actual binding17 is D2, not three layers");
 }
}

#[cfg(not(target_arch="wasm32"))]
pub(crate) use maps::{RawMaps,Retired as RetiredMaps};
