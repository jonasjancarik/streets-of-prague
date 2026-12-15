//! Narrow real Police beacon appendix over the existing pose owner.
use super::*;
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
pub(super) struct Beacon{pub pose:u32,pub bar:u32,pub pad:[u32;2]}
pub(super) const LAMPS:usize=64; // Source counts only actual lit LED faces.
pub(super) fn code(profile:Option<SourceProfile>)->Result<String>{
 let mut code=shader(profile)?;code.push_str(include_str!("police_beacons.wgsl"));
 code.push_str(if profile==Some(SourceProfile::BaseLightingAtmosphereNoPost){"\nfn police_fog(v:vec4<f32>,d:f32)->vec4<f32>{return source_apply_fog(v,d);}"}else{"\nfn police_fog(v:vec4<f32>,d:f32)->vec4<f32>{return v;}"});Ok(code)
}
pub(super) fn pipelines(r:&Renderer,code:String,pose:&wgpu::BindGroupLayout,material:&wgpu::BindGroupLayout,shared:Option<&wgpu::BindGroupLayout>,samples:u32)->([crate::antialiasing::Pipeline;2],Vec<impl Future<Output=Result<()>> + use<>>){
 use crate::antialiasing::street_variants;
 let portable=crate::road_pose::Mode::for_renderer(r)==crate::road_pose::Mode::UintTexture;
 let mut groups=vec![Some(&r.camera_layout),Some(pose),if portable{None}else{Some(material)}];if let Some(s)=shared{groups.push(Some(s));}
 let layout=r.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("same Police pose/Source beacon owner"),bind_group_layouts:&groups,immediate_size:0});
 let module=crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor{label:Some("actual Police LED/corona"),source:wgpu::ShaderSource::Wgsl(code.into())},r.shadow_quality());
 street_variants::prepare(r, |slot| {
 let halo = slot == 1;
 crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor{
 label:Some("Source Police beacon"),layout:Some(&layout),vertex:wgpu::VertexState{module:&module,entry_point:Some(if halo{"vs_police_halo"}else{"vs_police_led"}),compilation_options:Default::default(),buffers:&[]},fragment:Some(wgpu::FragmentState{module:&module,entry_point:Some(if halo{"fs_police_halo"}else{"fs_police_led"}),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:if shared.is_some(){SCENE_FORMAT}else{r.format},blend:halo.then_some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(!halo),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:None})
 }, street_variants::pop)
}
