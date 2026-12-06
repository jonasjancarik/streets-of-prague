//! Source Basic lining and lit portals. Shares the actual scene camera/fog owner.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
use anyhow::{Context,Result,ensure};
use std::{sync::Arc,time::Duration};
pub mod assets;
pub fn shader()->Result<String>{
    let full=crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let mut source=full[..full.find("@fragment").context("passage Source World vertex seam")?].to_owned();
    let at=source.find("struct Output").context("passage Source output")?;
    let end=at+source[at..].find("};").context("passage Source output end")?;
    source.insert_str(end,"@location(6) passage_uv:vec2<f32>,");
    ensure!(source.matches("@location(2) color: vec3<f32>)").count()==1&&source.matches("out.view_depth=out.clip.w;return out;").count()==1,"passage Source vertex contract");
    source=source.replace("@location(2) color: vec3<f32>)","@location(2) color: vec3<f32>,@location(3) passage_uv:vec2<f32>)").replace("out.view_depth=out.clip.w;return out;","out.passage_uv=passage_uv;out.view_depth=out.clip.w;return out;");
    source.push_str(include_str!("../../../shaders/native_passages.wgsl"));Ok(source)
}
pub(crate) struct Ready {owner:Arc<()>,shared:Arc<()>,samples:u32,pipeline:crate::antialiasing::Pipeline,binds:[wgpu::BindGroup;10],_textures:[wgpu::Texture;2],_finish:[wgpu::Buffer;10]}
impl Ready{
    pub(crate) fn check(&self,owner:&Arc<()>,shared:&Arc<()>,samples:u32)->Result<()>{ensure!(Arc::ptr_eq(&self.owner,owner)&&Arc::ptr_eq(&self.shared,shared)&&self.samples==samples,"passage renderer/atmosphere owner");Ok(())}
    pub(crate) fn bind<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,finish:u8){pass.set_pipeline(&self.pipeline);pass.set_bind_group(1,&self.binds[usize::from(finish)],&[]);}
}
impl crate::Renderer{
    pub async fn prepare_native_passages(&mut self,source:&assets::Prepared,samples:u32)->Result<()>{
        use wgpu::util::DeviceExt;
        crate::source_shaders::require_world_extension(&self.device)?;
        let generation=self.next_source_generation()?;ensure!(self.native_passages.is_none(),"passage kit already prepared");
        let shared=self.shared_atmosphere.as_ref().context("passage actual atmosphere")?;
        let light=self.shared_lighting.as_ref().context("passage shared light")?;shared.check(&self.lighting_owner,light.atmosphere_resources().3)?;
        ensure!([1,2,4,8].contains(&samples)&&source.retained_bytes()==assets::CPU_BYTES,"passage source/sample contract");
        ensure!(assets::GPU_BYTES+2*assets::CPU_BYTES as u64+8<=assets::PREPARATION_BYTES,"passage actual mip/uniform/upload staging credit");
        let limits=self.device.limits();ensure!(limits.max_texture_dimension_2d>=assets::WIDTH&&limits.max_bind_groups>=4,"passage resource limits");
        for format in[wgpu::TextureFormat::Rgba8Unorm,wgpu::TextureFormat::Rgba8UnormSrgb]{crate::building_plaster_mips::validate_format(self.adapter.get_texture_format_features(format),self.adapter.get_downlevel_capabilities().flags)?;}
        let code=shader()?;self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;
        let passage_picture=self.picture(&source.passage,[assets::WIDTH,assets::WIDTH],true)?;
        let shops_picture=self.picture(&source.shops,[assets::WIDTH,assets::WIDTH],true)?;
        let oom=self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);let validation=self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let passage=passage_picture.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let shops=shops_picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        let texture=|binding|wgpu::BindGroupLayoutEntry{binding,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None};
        let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source passage two actual atlases and finish"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:std::num::NonZeroU64::new(16)},count:None},texture(1),texture(2),
            wgpu::BindGroupLayoutEntry{binding:3,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
            wgpu::BindGroupLayoutEntry{binding:4,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},]});
        let sampler=self.device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Source passage atlas bilinear/trilinear"),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,anisotropy_clamp:1,..Default::default()});
        let stock_sampler=self.device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Source shop stock anisotropy4"),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,anisotropy_clamp:self.texture_filtering.authored(4),..Default::default()});
        let pv=passage.create_view(&Default::default());let sv=shops.create_view(&Default::default());
        let finish=std::array::from_fn::<_,10,_>(|i|self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source per-chunk passage finish"),contents:bytemuck::cast_slice(&[i as u32,0,0,0]),usage:wgpu::BufferUsages::UNIFORM}));
        let binds=std::array::from_fn(|i|self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source passage finish and immutable atlases"),layout:&layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:finish[i].as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&pv)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(&sv)},wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::Sampler(&sampler)},wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::Sampler(&stock_sampler)}]}));
        let empty=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("passage unused group2"),entries:&[]});
        let pl=self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("passage same camera/atmosphere"),bind_group_layouts:&[Some(&self.camera_layout),Some(&layout),Some(&empty),Some(&shared.layout)],immediate_size:0});
        let module=crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor{label:Some("actual Source unlit passage and lit portals"),source:wgpu::ShaderSource::Wgsl(code.into())},self.shadow_quality());
        let attrs=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        let pipeline=crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor{label:Some("Source passage DoubleSide opaque HDR"),layout:Some(&pl),vertex:wgpu::VertexState{module:&module,entry_point:Some("vs_main"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:44,step_mode:wgpu::VertexStepMode::Vertex,attributes:&attrs})]},fragment:Some(wgpu::FragmentState{module:&module,entry_point:Some("fs_passage"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:crate::source_scene::SCENE_FORMAT,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(true),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:None});
        let submission=self.queue.submit([]);let validation=validation.pop();let oom=oom.pop();
        let poll=self.device.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(Duration::from_secs(30))});
        let validation=validation.await;let oom=oom.await;poll?;
        self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;ensure!(validation.is_none()&&oom.is_none(),"passage prepare {validation:?} {oom:?}");
        self.native_passages=Some(Ready{owner:self.lighting_owner.clone(),shared:shared.token.clone(),samples,pipeline,binds,_textures:[passage,shops],_finish:finish});self.source_generation=generation;Ok(())
    }
    pub fn native_passages_ready(&self)->bool{self.native_passages.is_some()}
    pub fn retained_native_passage_gpu_bytes(&self)->u64{self.native_passages.as_ref().map_or(0,|r|r._textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum::<u64>()+r._finish.iter().map(wgpu::Buffer::size).sum::<u64>())}
}
