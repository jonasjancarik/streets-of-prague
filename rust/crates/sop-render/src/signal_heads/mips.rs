//! Cold raw NoColorSpace signal optics. Existing literal Three array mip path.
use crate::pipeline_builds::PipelineBuild as _;
use super::*;
use crate::building_plaster_mips as mip;
use sop_world::models::signal_heads::Atlas;
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const GPU_BYTES: u64 = 262144;
pub struct Textures {
    pub _textures: [wgpu::Texture; 2],
    pub views: [wgpu::TextureView; 2],
}
pub fn prepare(r: &Renderer, s: &PreparedSignalHeads, e: &mut wgpu::CommandEncoder) -> Textures {
    let d = &r.device;
    let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("signal raw optics mip layout"),
        entries: &mip::layout_entries(),
    });
    let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("source signal optics mips"),
        source: wgpu::ShaderSource::Wgsl(mip::WGSL.into()),
    });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("signal mip layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = d.build_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("linear raw optics mip pass"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("mainVS"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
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
    let sampler = d.create_sampler(&mip::mip_sampler());
    let no_flip = d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source raw optics noFlip"),
        size: crate::building_plaster_mips::NO_FLIP_BYTES,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let textures = std::array::from_fn(|i| {
        let (t, bytes) = s.atlas(if i == 0 {
            Atlas::Car
        } else {
            Atlas::Pedestrian
        });
        let width = t.width as u32;
        let height = t.height as u32;
        let levels = width.max(height).ilog2() + 1;
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("retained source signal atlas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: mip::USAGES,
            view_formats: &[],
        });
        r.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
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
        for level in 1..levels {
            let src = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: level - 1,
                mip_level_count: Some(1),
                base_array_layer: 0,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let dst = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: 0,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cold signal mip bind"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: no_flip.as_entire_binding(),
                    },
                ],
            });
            let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("source signal recursive mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        texture
    });
    let views = std::array::from_fn(|i| textures[i].create_view(&Default::default()));
    Textures {
        _textures: textures,
        views,
    }
}
