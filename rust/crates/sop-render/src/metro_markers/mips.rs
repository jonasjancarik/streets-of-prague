//! Literal existing Three Canvas mips, bounded retained arrays.
use crate::pipeline_builds::PipelineBuild as _;
use crate::building_plaster_mips;
use anyhow::Result;
use sop_world::models::metro_markers::{PreparedMetroMarkers, Print, Texture};
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub struct Textures {
    pub textures: [wgpu::Texture; 3],
    pub views: [wgpu::TextureView; 3],
    pub bytes: u64,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    no_flip: wgpu::Buffer,
}
pub fn retained_bytes(source: &PreparedMetroMarkers) -> u64 {
    let sum = |w: u32, h: u32, n: u64| {
        (0..(32 - w.max(h).leading_zeros()))
            .map(|l| u64::from((w >> l).max(1)) * u64::from((h >> l).max(1)) * 4 * n)
            .sum::<u64>()
    };
    sum(256, 656, (source.generic().len() as u64 + 8) * 2) + sum(64, 64, source.icons().len() as u64)
}
pub fn prepare(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &PreparedMetroMarkers,
    encoder: &mut wgpu::CommandEncoder,
) -> Result<Textures> {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("source Canvas mip layout"),
        entries: &building_plaster_mips::layout_entries(),
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("literal source Three Canvas mip shader"),
        source: wgpu::ShaderSource::Wgsl(building_plaster_mips::WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("source Canvas mip pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.build_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("source Canvas sRGB mip pass"),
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
    let sampler = device.create_sampler(&building_plaster_mips::mip_sampler());
    let no_flip = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zero initialized source noFlip uniform"),
        size: crate::building_plaster_mips::NO_FLIP_BYTES,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });

    let textures = std::array::from_fn(|group| {
        let (w, h, n) = if group == 2 {
            (64, 64, source.icons().len() as u32)
        } else {
            (256, 656, source.generic().len() as u32 + 8)
        };
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("retained metro Canvas array"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: n,
            },
            mip_level_count: 32 - w.max(h).leading_zeros(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: building_plaster_mips::USAGES,
            view_formats: &[],
        })
    });
    let views = std::array::from_fn(|i| {
        textures[i].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    });
    let out = Textures {
        textures,
        views,
        bytes: retained_bytes(source),
        layout,
        pipeline,
        sampler,
        no_flip,
    };
    for (i, p) in source.generic().iter().enumerate() {
        out.upload_pair(device, queue, encoder, i as u32, p);
    }
    for (i, t) in source.icons().iter().enumerate() {
        out.upload(device, queue, encoder, 2, i as u32, t);
    }
    Ok(out)
}
impl Textures {
    pub fn upload_pair(
        &self,
        device: &wgpu::Device,
    queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        layer: u32,
        p: &Print,
    ) {
        for (group, t) in p.textures().iter().enumerate() {
            self.upload(device, queue, encoder, group, layer, t);
        }
    }
    fn upload(
        &self,
        device: &wgpu::Device,
    queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        group: usize,
        layer: u32,
        t: &Texture,
    ) {
        let texture = &self.textures[group];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            t.rgba(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(t.width * 4),
                rows_per_image: Some(t.height),
            },
            wgpu::Extent3d {
                width: t.width,
                height: t.height,
                depth_or_array_layers: 1,
            },
        );
        for level in 1..t.mip_levels() {
            let src = texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("source previous single mip/layer"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: level - 1,
                mip_level_count: Some(1),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let dst = texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("source next single mip/layer"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cold source Canvas mip binding"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.no_flip.as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("source Canvas previous-to-next mip"),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
