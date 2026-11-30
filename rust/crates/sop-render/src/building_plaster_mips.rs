//! Standalone pre-Ready resource preparation; no family installation/coarse hiding.
//! This checkpoint is Native only. Exact source/native GPU hashes remain a gate.
use super::building_plaster_base::{
    BASE_BYTES, CanonicalPlasterBase, LEVELS, MIP_BYTES, SOURCE_VERSION, WIDTH,
};
#[cfg(not(target_arch = "wasm32"))]
use anyhow::Context;
use anyhow::{Result, ensure};
use std::{num::NonZeroU64, sync::Arc};
pub const WGSL: &str = include_str!("../../../shaders/plaster_mips.wgsl");
pub const PREPARATION_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const USAGES: wgpu::TextureUsages = wgpu::TextureUsages::COPY_SRC
    .union(wgpu::TextureUsages::COPY_DST)
    .union(wgpu::TextureUsages::TEXTURE_BINDING)
    .union(wgpu::TextureUsages::RENDER_ATTACHMENT);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparationPlan {
    pub retained_texture_bytes: u64,
    pub uploaded_base_bytes: u64,
    pub temporary_uniform_bytes: u64,
    pub passes: u32,
    pub temporary_views: u32,
    pub temporary_binds: u32,
    pub temporary_bundles: u32,
}
pub const PLAN: PreparationPlan = PreparationPlan {
    retained_texture_bytes: MIP_BYTES,
    uploaded_base_bytes: BASE_BYTES as u64,
    temporary_uniform_bytes: 4,
    passes: LEVELS - 1,
    temporary_views: 18,
    temporary_binds: 9,
    temporary_bundles: 9,
};
pub fn validate_limits(l: &wgpu::Limits) -> Result<PreparationPlan> {
    ensure!(
        l.max_texture_dimension_2d >= WIDTH
            && l.max_texture_array_layers >= 1
            && l.max_bind_groups >= 1
            && l.max_bind_groups_plus_vertex_buffers >= 1
            && l.max_bindings_per_bind_group >= 3
            && l.max_sampled_textures_per_shader_stage >= 1
            && l.max_samplers_per_shader_stage >= 1
            && l.max_uniform_buffers_per_shader_stage >= 1
            && l.max_uniform_buffer_binding_size >= 4
            && l.max_buffer_size >= 4
            && l.max_non_sampler_bindings >= 2
            && l.max_buffers_and_acceleration_structures_per_shader_stage >= 1
            && l.max_inter_stage_shader_variables >= 2
            && l.max_color_attachments >= 1
            && l.max_color_attachment_bytes_per_sample >= 8,
        "source plaster mip limits unsupported"
    );
    Ok(PLAN)
}
pub fn validate_format(
    f: wgpu::TextureFormatFeatures,
    downlevel: wgpu::DownlevelFlags,
) -> Result<()> {
    ensure!(
        f.allowed_usages.contains(USAGES)
            && f.flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
        "source plaster needs filtered renderable/copyable RGBA8Unorm"
    );
    ensure!(
        downlevel.contains(
            wgpu::DownlevelFlags::NON_POWER_OF_TWO_MIPMAPPED_TEXTURES
                | wgpu::DownlevelFlags::ANISOTROPIC_FILTERING
        ),
        "source plaster NPOT mips/anisotropy unsupported"
    );
    Ok(())
}
pub fn mip_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("literal source min-linear mip sampler"),
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    }
}
pub fn material_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source plaster repeat linear anisotropy4"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
pub fn source_view(level: u32) -> Result<wgpu::TextureViewDescriptor<'static>> {
    ensure!(level < LEVELS - 1, "source mip index");
    Ok(wgpu::TextureViewDescriptor {
        label: Some("source previous single mip array view"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some(1),
        ..Default::default()
    })
}
pub fn destination_view(level: u32) -> Result<wgpu::TextureViewDescriptor<'static>> {
    ensure!((1..LEVELS).contains(&level), "destination mip index");
    Ok(wgpu::TextureViewDescriptor {
        label: Some("source next single mip destination"),
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some(1),
        ..Default::default()
    })
}
pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(4),
            },
            count: None,
        },
    ]
}
/// Fully submitted/completed texture resources; not a material/profile qualification.
/// Constructor/owner/resources stay crate-private. SourceScene is never changed.
pub struct ReadyPlaster {
    owner: Arc<()>,
    texture: wgpu::Texture,
    _view: wgpu::TextureView,
    _sampler: wgpu::Sampler,
}
impl ReadyPlaster {
    pub fn mip_count(&self) -> u32 {
        self.texture().mip_level_count()
    }
    pub const fn source_version(&self) -> &'static str {
        SOURCE_VERSION
    }
    pub const fn plan(&self) -> PreparationPlan {
        PLAN
    }
    pub(crate) fn check_owner(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner),
            "plaster renderer owner mismatch"
        );
        Ok(())
    }
    pub(crate) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}
/// Integration forwarder supplies the Renderer-owned Arc. No externally supplied
/// owner can manufacture ReadyPlaster through the public module API.
pub(crate) async fn prepare(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    owner: &Arc<()>,
    base: &CanonicalPlasterBase,
    format: wgpu::TextureFormatFeatures,
    downlevel: wgpu::DownlevelFlags,
) -> Result<ReadyPlaster> {
    validate_limits(&device.limits())?;
    validate_format(format, downlevel)?;
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (queue, owner, base);
        anyhow::bail!("source plaster GPU mip readiness is not qualified on Wasm; no CPU fallback");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        prepare_native(device, queue, owner, base).await
    }
}
#[cfg(not(target_arch = "wasm32"))]
async fn prepare_native(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    owner: &Arc<()>,
    base: &CanonicalPlasterBase,
) -> Result<ReadyPlaster> {
    let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canonical source plaster GPU mips"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: WIDTH,
            depth_or_array_layers: 1,
        },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: USAGES,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        base.rgba_upload(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 4),
            rows_per_image: Some(WIDTH),
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: WIDTH,
            depth_or_array_layers: 1,
        },
    );
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("literal source plaster mip group0"),
        entries: &layout_entries(),
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("literal Three187 array mip shader"),
        source: wgpu::ShaderSource::Wgsl(WGSL.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("standalone source mip layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("source array-layer0 RGBA8 mip pipeline"),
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
                format: FORMAT,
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
    let sampler_mip = device.create_sampler(&mip_sampler());
    let no_flip = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("literal source zero noFlip4"),
        size: 4,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let sources: [wgpu::TextureView; 9] = std::array::from_fn(|i| {
        texture.create_view(&source_view(i as u32).expect("fixed source plan"))
    });
    let destinations: [wgpu::TextureView; 9] = std::array::from_fn(|i| {
        texture.create_view(&destination_view(i as u32 + 1).expect("fixed destination plan"))
    });
    let binds: [wgpu::BindGroup; 9] = std::array::from_fn(|i| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preparation-only previous mip binding"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler_mip),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sources[i]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: no_flip.as_entire_binding(),
                },
            ],
        })
    });
    let bundles: [wgpu::RenderBundle; 9] = std::array::from_fn(|i| {
        let mut b = device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
            label: Some("literal source three-vertex mip bundle"),
            color_formats: &[Some(FORMAT)],
            depth_stencil: None,
            sample_count: 1,
            multiview: None,
        });
        b.set_pipeline(&pipeline);
        b.set_bind_group(0, &binds[i], &[]);
        b.draw(0..3, 0..1);
        b.finish(&Default::default())
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("retained source plaster full mip sampling view"),
        dimension: Some(wgpu::TextureViewDimension::D2),
        ..Default::default()
    });
    let sampler = device.create_sampler(&material_sampler());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("source nine ordered mip preparation passes"),
    });
    for i in 0..9 {
        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("literal previous-to-next mip"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &destinations[i],
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
        p.execute_bundles(std::iter::once(&bundles[i]));
    }
    let submission = queue.submit([encoder.finish()]);
    // Pop both scopes in LIFO order BEFORE any await (wgpu30 guard is !Send).
    let validation = validation.pop();
    let oom = oom.pop();
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(PREPARATION_WAIT),
        })
        .context("bounded source plaster mip preparation wait")?;
    let validation = validation.await;
    let oom = oom.await;
    ensure!(
        validation.is_none() && oom.is_none(),
        "source plaster preparation failed: {validation:?} {oom:?}"
    );
    Ok(ReadyPlaster {
        owner: Arc::clone(owner),
        texture,
        _view: view,
        _sampler: sampler,
    })
}
