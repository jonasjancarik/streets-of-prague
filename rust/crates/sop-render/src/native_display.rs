//! Complete source display9 branch, within the explicit Native atmosphere profile.
//! Opaque Lambert + emissive interiors/reflection and shared mapped shadow0 lamps.
//! Scene reflections and full Source shadow tiers remain separate.
crate::antialiasing::visit::fields!(ReadyNativeDisplay; pipeline, glass; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    CameraUniform,
    display_textures::CanonicalDisplayTextures,
    native_stone::{NativeStoneFrame, ReadyNativeStone},
    shared_lighting::LightingUniform,
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
pub const WGSL: &str = concat!(include_str!("../../../shaders/native_display.wgsl"),include_str!("../../../shaders/shop_prints.wgsl"));
pub fn sun_shader()->String{crate::sun_shadows::material_shader(&format!("{WGSL}\n{}",crate::native_stone::tags::SHADER))}
pub const FRAME_UPLOAD_BYTES: u64 = 32;
#[derive(Clone, Copy, Debug)]
pub struct NativeDisplayFrame {
    stone: NativeStoneFrame,
    uniform: DisplayUniform,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DisplayUniform {
    cut: [f32; 4],
    parameters: [f32; 4],
}
impl NativeDisplayFrame {
    pub(crate) fn with_cut(mut self,cut:[f32;4])->Self{self.stone=self.stone.with_cut(cut);self.uniform.cut=cut;self}
    pub(crate) fn stone(&self) -> NativeStoneFrame {
        self.stone
    }
    pub fn new(stone: NativeStoneFrame, close_relief: bool) -> Self {
        Self {
            uniform: DisplayUniform {
                cut: stone.material().cut(),
                parameters: [stone.material().wet(), f32::from(close_relief), 0., 0.],
            },
            stone,
        }
    }
    pub(crate) fn with_ground_controls(mut self,c:sop_world::ground_quality::Controls)->Self{
        self.stone=self.stone.with_look(c.look);
        self.uniform.parameters[1]=f32::from(c.close_relief);
        self.uniform.parameters[2]=if c.look {0.} else {2.};
        self
    }
    pub fn check(&self, camera: &CameraUniform, lighting: &LightingUniform) -> Result<()> {
        self.stone.check(camera, lighting)
    }
    pub fn uniform_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(&self.uniform)
    }
    pub(crate) fn check_stone(&self, stone: &NativeStoneFrame) -> Result<()> {
        ensure!(
            self.stone.transforms().bytes() == stone.transforms().bytes()
                && bytemuck::bytes_of(self.stone.material())
                    == bytemuck::bytes_of(stone.material()),
            "display/stone material snapshot mismatch"
        );
        Ok(())
    }
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    crate::native_stone::validate_limits(l)?;
    ensure!(
        l.max_texture_dimension_2d >= 5120
            && l.max_bindings_per_bind_group >= 16
            && l.max_samplers_per_shader_stage >= 7
            && l.max_sampled_textures_per_shader_stage >= 12,
        "source display aggregate limits"
    );
    Ok(())
}
pub fn sampler(strips: bool) -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source display sRGB trilinear"),
        address_mode_u: if strips {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        },
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: if strips { 1 } else { 4 },
        ..Default::default()
    }
}
pub(crate) fn entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut e = crate::native_stone::material_layout_entries().to_vec();
    for (binding, sample) in [(4, true), (5, false), (6, true), (7, false)] {
        let mut v = e[if sample { 1 } else { 2 }];
        v.binding = binding;
        e.push(v);
    }
    e
}
mod fronts;
mod packed;
pub use packed::ShopTextures;
pub use fronts::GPU_BYTES as FRONT_BYTES;
pub(crate) mod layers;
pub use layers::GPU_BYTES as LAYER_BYTES;
pub(crate) mod glass;
pub(crate) struct ReadyNativeDisplay {
    fronts:wgpu::Texture,
    pub(crate) vinyl:wgpu::Texture,
    pub(crate) front_view:wgpu::TextureView,
    pub(crate) layer_view:wgpu::TextureView,
    /// Shopfront glass and the rooms behind it, laid over the finished street.
    glass: crate::antialiasing::Pipeline,
    glass_material: wgpu::BindGroup,
    pub(crate) token: Arc<()>,
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    samples: u32,
    frame: crate::frame_uniform::FrameUniform<32>,
    material: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    _textures: [wgpu::Texture; 2],
    /// The strips are the car environment's texture (charged there).
    strips_shared: bool,
}
impl ReadyNativeDisplay {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &crate::device_loss::DeviceLossState,
        camera: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        mask:&crate::shop_signs::PreparedShopSigns,
        packed: Option<&ShopTextures>,
        initial: &NativeDisplayFrame,
        shared_strips: Option<&wgpu::Texture>,
        filtering:crate::texture_filtering::Filtering,
        shops_picture:crate::texture_resolution::Picture<'_>,
        strips_picture:Option<crate::texture_resolution::Picture<'_>>,
    ) -> Result<Self> {
        validate_limits(&device.limits())?;
        stone.check(owner, shared)?;
        loss.poll_and_check(device, owner)?;
        let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb);
        crate::building_plaster_mips::validate_format(
            features,
            adapter.get_downlevel_capabilities().flags,
        )?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shops = shops_picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        // One canonical strips texture: the car environment's when it has it.
        let strips = match shared_strips {
            Some(t) => t.clone(),
            None => strips_picture.expect("preflighted unshared strips").prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb),
        };
        let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("display frame32"),
            contents: initial.uniform_bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        crate::building_plaster_mips::validate_format(adapter.get_texture_format_features(crate::native_shop_signs::MASK_FORMAT),adapter.get_downlevel_capabilities().flags)?;
        let vinyl=crate::native_masonry::prepare_image(device,queue,mask.rgba(),crate::shop_signs::WIDTH,crate::shop_signs::HEIGHT);
        let vinyl_view=vinyl.create_view(&Default::default());
        let fronts=fronts::create(device,queue,packed.map(ShopTextures::fronts));
        let front_view=fronts.create_view(&Default::default());
        let layer_view=layers::view(&layers::create(device,queue,packed.map(ShopTextures::layers)));
        let mut layout_entries=entries();
        let mut art=layout_entries[1];art.binding=13;layout_entries.push(art);art.binding=11;layout_entries.push(art);
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("retained source display material"),
            entries: &crate::native_stone::tags::layout(layout_entries.clone()),
        });
        let glass_layout = glass::layout(device, layout_entries);
        let plaster = stone.plaster_view();
        let shop_view = shops.create_view(&Default::default());
        let strip_view = strips.create_view(&Default::default());
        let samplers = [
            device.create_sampler(&filtering.sampler(crate::building_plaster_mips::material_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_stone::noise_sampler())),
            device.create_sampler(&filtering.sampler(sampler(false))),
            device.create_sampler(&filtering.sampler(sampler(true))),
        ];
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source display prepared textures"),
            layout: &material_layout,
            entries: &[
                stone.tags.image(), stone.tags.relief(),crate::native_stone::tags::binding(&crate::native_stone::tags::sampler(device,filtering)),
                wgpu::BindGroupEntry {
                    binding:11,resource:wgpu::BindingResource::TextureView(&vinyl_view)},
                wgpu::BindGroupEntry{binding: 13,resource:wgpu::BindingResource::TextureView(&front_view)},
                wgpu::BindGroupEntry{binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&plaster),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&samplers[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&samplers[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&shop_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&samplers[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&strip_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&samplers[3]),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("display unchanged camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera),
                Some(&material_layout),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("source opaque display Lambert emissive"),
            source: wgpu::ShaderSource::Wgsl(sun_shader().into()),
        },stone.shadow_quality());
        let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
        let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
        // The opaque shop windows and their glass are two long shaders: compile them side by side.
        let ([pipeline,glass],workers) = crate::antialiasing::street_variants::prepare_on(adapter,device,|slot|if slot==1 {
            glass::pipeline(device, [camera, &glass_layout, &stone.transform_layout, shared_layout], stone)
        } else { crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source display HDR/depth32"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 44,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a0,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 36,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a1,
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_display"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: stone.sample_count(),
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })},crate::antialiasing::street_variants::pop);
        let glass_material = glass::material(device, &glass_layout, stone, filtering, [&vinyl_view, &front_view, &layer_view, &strip_view], frame.as_entire_binding());
        let submission = queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(device, queue, submission, loss, owner, Duration::from_secs(30), "bounded native_display resource preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for worker in workers {worker.await?;}
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "source display preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            token: Arc::new(()),
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            samples: stone.sample_count(),
            frame: frame.into(),
            material,
            pipeline,
            _textures: [shops, strips],fronts,front_view,layer_view,glass,glass_material,vinyl,
            strips_shared: shared_strips.is_some(),
        })
    }
    pub(crate) fn check(
        &self,
        owner: &Arc<()>,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner)
                && Arc::ptr_eq(shared, &self.shared)
                && Arc::ptr_eq(&stone.token, &self.stone)
                && self.samples == stone.sample_count(),
            "display renderer/atmosphere/stone owner mismatch"
        );
        stone.check(owner, shared)
    }
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &NativeDisplayFrame, stats: &mut crate::diagnostics::DrawStats) {
        self.frame.upload(queue, frame.uniform_bytes(), stats);
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone) {
        self.bind_for_pass(pass,stone,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone, pipeline:Option<&'a wgpu::RenderPipeline>) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        pass.set_bind_group(1, &self.material, &[]);
        stone.bind_transform(pass);
    }
    /// The pass after the opaque street. The same chunks are drawn again; all but the modelled
    /// shopfronts' panes and rooms fall away in the vertex stage.
    pub(crate) fn bind_glass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone) {
        pass.set_pipeline(&self.glass);
        pass.set_bind_group(1, &self.glass_material, &[]);
        stone.bind_transform(pass);
    }
    pub(super) fn shop_texture(&self)->wgpu::Texture{self._textures[0].clone()}
    pub(crate) fn views(&self) -> [wgpu::TextureView; 2] {
        self._textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()))
    }
}

// Same source TexturePassUtils array-layer shader, now rendered to sRGB as
// source getFormat(RGBAFormat,UnsignedByteType,SRGBColorSpace) specifies.
impl crate::Renderer {
    /// Cold only, AFTER Stone/Atmosphere and BEFORE preparing SourceScene.
    /// Retained geometry continues using FlatLit if this optional kit is absent.
    pub async fn prepare_native_displays(
        &mut self,
        assets: &CanonicalDisplayTextures,
        initial: &NativeDisplayFrame,
    ) -> Result<()> {
        let mask=crate::shop_signs::PreparedShopSigns::embedded()?;
        self.prepare_native_displays_mask(assets,initial,&mask).await
    }
    pub async fn prepare_native_displays_mask(&mut self,assets:&CanonicalDisplayTextures,initial:&NativeDisplayFrame,mask:&crate::shop_signs::PreparedShopSigns)->Result<()> {
        self.prepare_shop_displays(assets, initial, mask, None).await
    }
    pub async fn prepare_shop_displays(
        &mut self,
        assets: &CanonicalDisplayTextures,
        initial: &NativeDisplayFrame,
        mask: &crate::shop_signs::PreparedShopSigns,
        packed: Option<&ShopTextures>,
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.native_display.is_none(),
            "native displays already prepared"
        );
        let stone = self
            .native_stone
            .as_ref()
            .context("display requires installed stone resources")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("display requires installed atmosphere")?;
        if let Some(scene) = self.source_scene.as_ref() {
            ensure!(
                scene.sample_count() == stone.sample_count(),
                "display/source sample mismatch"
            );
        }
        let ready = ReadyNativeDisplay::prepare(
            &self.adapter,
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &atmosphere.layout,
            &atmosphere.token,
            stone,
            mask,
            packed,
            initial,
            self.car_environment
                .as_ref()
                .and_then(crate::car_environment::CarEnvironment::strips_texture),
            self.texture_filtering,
            self.picture(assets.shops(),[1024,5120],true)?,
            self.car_environment.as_ref().and_then(crate::car_environment::CarEnvironment::strips_texture).is_none().then(||self.picture(assets.strips(),[1024,896],true)).transpose()?,
        )
        .await?;
        let shared = ready.strips_shared;
        self.native_display = Some(ready);
        if shared {
            self.mark_car_strips_shared();
        }
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_displays_ready(&self) -> bool {
        self.native_display.is_some()
    }
    pub fn retained_native_display_buffer_bytes(&self) -> u64 {
        if self.native_display.is_some() { 32 } else { 0 }
    }
    pub fn retained_native_display_texture_bytes(&self)->u64{self.native_display.as_ref().map_or(0,|d|crate::block_textures::bytes(&d.fronts)+LAYER_BYTES+d._textures.iter().take(if d.strips_shared{1}else{2}).map(crate::texture_resolution::rgba_texture_bytes).sum::<u64>())}
    pub fn retained_native_display_bytes(&self) -> u64 {
        self.retained_native_display_buffer_bytes() + self.retained_native_display_texture_bytes()
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativeDisplay{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
