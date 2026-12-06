//! Complete source display9 branch, within the explicit Native atmosphere profile.
//! Opaque Lambert + emissive interiors/reflection and shared mapped shadow0 lamps.
//! Scene reflections and full Source shadow tiers remain separate.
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
pub const WGSL: &str = include_str!("../../../shaders/native_display.wgsl");
pub fn sun_shader()->String{crate::sun_shadows::material_shader(WGSL)}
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
        self.stone=self.stone.with_look(c.look);self.uniform.parameters[1]=f32::from(c.close_relief);self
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
        l.max_texture_dimension_2d >= 1024
            && l.max_bindings_per_bind_group >= 8
            && l.max_samplers_per_shader_stage >= 6
            && l.max_sampled_textures_per_shader_stage >= 9,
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
pub(crate) struct ReadyNativeDisplay {
    pub(crate) token: Arc<()>,
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    samples: u32,
    frame: wgpu::Buffer,
    material: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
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
        assets: &CanonicalDisplayTextures,
        initial: &NativeDisplayFrame,
        shared_strips: Option<&wgpu::Texture>,
        filtering:crate::texture_filtering::Filtering,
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
        let shops = prepare_image(device, queue, assets.shops(), 1024, 1024);
        // One canonical strips texture: the car environment's when it has it.
        let strips = match shared_strips {
            Some(t) => t.clone(),
            None => prepare_image(device, queue, assets.strips(), 1024, 896),
        };
        let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("display frame32"),
            contents: initial.uniform_bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("retained source display material"),
            entries: &entries(),
        });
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
                wgpu::BindGroupEntry {
                    binding: 0,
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
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
        });
        let submission = queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(device, queue, submission, loss, owner, Duration::from_secs(30), "bounded native_display resource preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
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
            frame,
            material,
            pipeline,
            _textures: [shops, strips],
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
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &NativeDisplayFrame) {
        queue.write_buffer(&self.frame, 0, frame.uniform_bytes());
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.material, &[]);
        stone.bind_transform(pass);
    }
    pub(crate) fn views(&self) -> [wgpu::TextureView; 2] {
        self._textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()))
    }
}

// Same source TexturePassUtils array-layer shader, now rendered to sRGB as
// source getFormat(RGBAFormat,UnsignedByteType,SRGBColorSpace) specifies.
pub(crate) fn prepare_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> wgpu::Texture {
    let levels = 32 - width.max(height).leading_zeros();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("source display canonical sRGB mip chain"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: crate::building_plaster_mips::USAGES,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("source sRGB mip preparation"),
        entries: &crate::building_plaster_mips::layout_entries(),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("display source mip pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module( wgpu::ShaderModuleDescriptor {
        label: Some("literal Three187 mip shader"),
        source: wgpu::ShaderSource::Wgsl(crate::building_plaster_mips::WGSL.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("display source linear-filter sRGB mip output"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("mainVS"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("main_2d_array"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let sampler = device.create_sampler(&crate::building_plaster_mips::mip_sampler());
    let no_flip = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source zero noFlip16"),
        size: crate::building_plaster_mips::NO_FLIP_BYTES,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("source ordered sRGB mip passes"),
    });
    for level in 1..levels {
        let source = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_mip_level: level - 1,
            mip_level_count: Some(1),
            array_layer_count: Some(1),
            ..Default::default()
        });
        let destination = texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        });
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source previous sRGB mip"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: no_flip.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("source sRGB mip"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &destination,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &binding, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
    texture
}
impl crate::Renderer {
    /// Cold only, AFTER Stone/Atmosphere and BEFORE preparing SourceScene.
    /// Retained geometry continues using FlatLit if this optional kit is absent.
    pub async fn prepare_native_displays(
        &mut self,
        assets: &CanonicalDisplayTextures,
        initial: &NativeDisplayFrame,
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
            assets,
            initial,
            self.car_environment
                .as_ref()
                .and_then(crate::car_environment::CarEnvironment::strips_texture),
            self.texture_filtering,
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
    pub fn retained_native_display_texture_bytes(&self) -> u64 {
        match &self.native_display {
            Some(d) if d.strips_shared => {
                crate::display_textures::GPU_TEXTURE_BYTES
                    - crate::car_environment::STRIP_TEXTURE_BYTES
            }
            Some(_) => crate::display_textures::GPU_TEXTURE_BYTES,
            None => 0,
        }
    }
    pub fn retained_native_display_bytes(&self) -> u64 {
        self.retained_native_display_buffer_bytes() + self.retained_native_display_texture_bytes()
    }
}
