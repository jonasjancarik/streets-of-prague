//! Source kind0 masonry on original retained facade streams.
crate::antialiasing::visit::fields!(ReadyNativeMasonry; pipeline);
mod filtering;
use crate::{
    masonry_mask::{self, CanonicalMasonryMask},
    native_display::ReadyNativeDisplay,
    native_stone::ReadyNativeStone,
    native_windows::ReadyNativeWindow,
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
/// One format for raw-mask capability, allocation and every mip destination.
pub const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Logical GPU/upload overlap; driver/compiler allocations are device-owned.
pub const PREPARATION_BYTES: u64 = 12 * 1024 * 1024;
pub const PREPARATION_PAYLOAD_BYTES: u64 =
    masonry_mask::GPU_BYTES + masonry_mask::BASE_BYTES as u64 + crate::building_plaster_mips::NO_FLIP_BYTES;
pub fn shader() -> String {
    let source = crate::native_windows::sun_shader();
    let at = source
        .find("@fragment fn fs_windows")
        .expect("source native windows fragment seam");
    format!(
        "{}\n{}\n{}",
        &source[..at],
        crate::native_stone::tags::SHADER,
        // streetWallNormal uses a constant plaster slope for masonry,
        // like reveals and plinths. Close relief scales non-stone only.
        include_str!("../../../shaders/native_masonry.wgsl")
    )
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    crate::native_windows::validate_limits(l)?;
    ensure!(
        l.max_texture_dimension_2d >= 3072
            && l.max_bindings_per_bind_group >= 16
            && l.max_sampled_textures_per_shader_stage >= 12
            && l.max_samplers_per_shader_stage >= 9
            && l.max_non_sampler_bindings >= 16,
        "masonry aggregate resource caps"
    );
    Ok(())
}
pub fn mask_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("Source facade masks clamp linear mip aniso4"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
fn entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut e = crate::native_windows::entries();
    let mut t = e[1];
    t.binding = 11;
    e.push(t);
    let mut s = e[2];
    s.binding = 12;
    e.push(s);
    e
}
pub(crate) struct ReadyNativeMasonry {
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    windows: Arc<()>,
    material: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    _texture: wgpu::Texture,
}
impl ReadyNativeMasonry {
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
        display: &ReadyNativeDisplay,
        windows: &ReadyNativeWindow,
        _assets: &CanonicalMasonryMask,
        filtering:crate::texture_filtering::Filtering,
        picture:crate::texture_resolution::Picture<'_>,
    ) -> Result<Self> {
        validate_limits(&device.limits())?;
        ensure!(
            PREPARATION_PAYLOAD_BYTES <= PREPARATION_BYTES,
            "masonry preparation payload budget"
        );
        windows.check(owner, shared, stone, display)?;
        loss.poll_and_check(device, owner)?;
        crate::building_plaster_mips::validate_format(
            adapter.get_texture_format_features(MASK_FORMAT),
            adapter.get_downlevel_capabilities().flags,
        )?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mask = picture.prepare_mips(MASK_FORMAT);
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("retained source masonry material"),
            entries: &crate::native_stone::tags::layout(entries()),
        });
        let plaster = stone.plaster_view();
        let [shop_view, strip_view] = display.views();
        let atlas_view = windows.masonry_atlas();
        let atlas_sampler = device.create_sampler(&filtering.sampler(crate::native_windows::sampler()));
        let mask_sampler = device.create_sampler(&filtering.sampler(mask_sampler()));
        let mask_view = mask.create_view(&Default::default());
        let samplers = [
            device.create_sampler(&filtering.sampler(crate::building_plaster_mips::material_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_stone::noise_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(false))),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(true))),
        ];
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source masonry shared textures and raw mask"),
            layout: &material_layout,
            entries: &[
                stone.tags.image(), stone.tags.relief(),crate::native_stone::tags::binding(&crate::native_stone::tags::sampler(device,filtering)),
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: windows.material_frame_binding(),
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
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: windows.masonry_tables(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::Sampler(&mask_sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("masonry unchanged camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera),
                Some(&material_layout),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("source masonry Lambert grain relief"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        },stone.shadow_quality());
        let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
        let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
        let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source masonry HDR/depth32"),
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
                entry_point: Some("fs_masonry"),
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
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .context("bounded masonry preparation")?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "masonry preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            windows: windows.token.clone(),
            material,
            pipeline,
            _texture: mask,
        })
    }
    pub(crate) fn check(
        &self,
        owner: &Arc<()>,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
        windows: &ReadyNativeWindow,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner)
                && Arc::ptr_eq(&self.shared, shared)
                && Arc::ptr_eq(&self.stone, &stone.token)
                && Arc::ptr_eq(&self.windows, &windows.token),
            "masonry resource owner mismatch"
        );
        windows.check(owner, shared, stone, display)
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
}
pub(crate) fn prepare_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> wgpu::Texture {
    let levels = 32 - width.max(height).leading_zeros();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Source raw RED/GREEN mask mip chain"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: MASK_FORMAT,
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
        label: Some("Source raw mask mip preparation"),
        entries: &crate::building_plaster_mips::layout_entries(),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Source raw mask mip pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module( wgpu::ShaderModuleDescriptor {
        label: Some("literal Three187 mip shader"),
        source: wgpu::ShaderSource::Wgsl(crate::building_plaster_mips::WGSL.into()),
    });
    let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
        label: Some("Source raw mask linear-filter mip output"),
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
                format: MASK_FORMAT,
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
        label: Some("source ordered raw mask mip passes"),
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
            label: Some("source previous raw mask mip"),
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
            label: Some("Source raw mask mip"),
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
    pub async fn prepare_native_masonry(&mut self, mask: &CanonicalMasonryMask) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none(),
            "masonry must prepare before SourceScene"
        );
        ensure!(self.native_masonry.is_none(), "masonry already prepared");
        let stone = self
            .native_stone
            .as_ref()
            .context("masonry requires stone")?;
        let display = self
            .native_display
            .as_ref()
            .context("masonry requires display")?;
        let windows = self
            .native_windows
            .as_ref()
            .context("masonry requires window atlas")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("masonry requires atmosphere")?;
        let ready = ReadyNativeMasonry::prepare(
            &self.adapter,
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &atmosphere.layout,
            &atmosphere.token,
            stone,
            display,
            windows,
            mask,
            self.texture_filtering,
            self.picture(mask.rgba(),[masonry_mask::WIDTH,masonry_mask::HEIGHT],true)?,
        )
        .await?;
        self.native_masonry = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_masonry_ready(&self) -> bool {
        self.native_masonry.is_some()
    }
    pub fn retained_native_masonry_texture_bytes(&self) -> u64 {
        self.native_masonry.as_ref().map_or(0,|r|crate::texture_resolution::rgba_texture_bytes(&r._texture))
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativeMasonry{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
