//! Same raw linear-filter mip construction for authenticated RG/RGBA and opaque RGB8.
pub(crate) fn prepare_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: &[u8],
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    channels: u32,
) -> wgpu::Texture {
    prepare_with_upload(device, queue, width, height, format, |texture| {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * channels),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    })
}
/// Exact opaque expansion into an already charged, private texture region.
/// The caller retains the prepaid bounded batch across cold frames.
pub(crate) fn upload_rgb_rows(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    rgb: &[u8],
    size: [u32; 2],
    first: u32,
    count: u32,
    batch: &mut [u8],
) -> anyhow::Result<()> {
    let [width, height] = size;
    anyhow::ensure!(
        (1..=4096).contains(&width)
            && (1..=4096).contains(&height)
            && rgb.len() == width as usize * height as usize * 3
            && first < height
            && count > 0
            && count <= height - first,
        "landmark actual RGB8 upload domain"
    );
    let stride = width as usize * 4;
    anyhow::ensure!(
        batch.len() >= stride && batch.len() <= sop_world::models::landmarks::UPLOAD_SCRATCH_BYTES,
        "landmark prepaid upload batch"
    );
    let rows = batch.len() / stride;
    for y in (first as usize..(first + count) as usize).step_by(rows) {
        let count = rows.min((first + count) as usize - y);
        let source = &rgb[y * width as usize * 3..(y + count) * width as usize * 3];
        for (p, out) in source
            .as_chunks::<3>()
            .0
            .iter()
            .zip(batch.as_chunks_mut::<4>().0.iter_mut())
        {
            out[..3].copy_from_slice(p);
            out[3] = 255;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &batch[..count * stride],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(count as u32),
            },
            wgpu::Extent3d {
                width,
                height: count as u32,
                depth_or_array_layers: 1,
            },
        );
    }
    Ok(())
}

pub(crate) fn prepare_with_upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    upload: impl FnOnce(&wgpu::Texture),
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
        format,
        usage: crate::building_plaster_mips::USAGES,
        view_formats: &[],
    });
    upload(&texture);
    let mips = Mips::new(device, format);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("source ordered raw mask mip passes"),
    });
    for level in 1..levels {
        let size = [(width >> level).max(1), (height >> level).max(1)];
        mips.encode(device, &mut encoder, &texture, level, 0..size[1], size);
    }
    queue.submit([encoder.finish()]);
    texture
}

pub(crate) struct Mips {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    no_flip: wgpu::Buffer,
}
impl Mips {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source raw mask mip preparation"),
            entries: &crate::building_plaster_mips::layout_entries(),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Source raw mask mip pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("literal Three187 mip shader"),
            source: wgpu::ShaderSource::Wgsl(crate::building_plaster_mips::WGSL.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                    format,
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
        Self {
            layout,
            pipeline,
            sampler,
            no_flip,
        }
    }
    pub(crate) fn uniform_bytes(&self) -> u64 {
        self.no_flip.size()
    }
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        level: u32,
        stripe: std::ops::Range<u32>,
        size: [u32; 2],
    ) {
        let row = stripe.start;
        let rows = stripe.end - stripe.start;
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
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.no_flip.as_entire_binding(),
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
                    load: if row == 0 {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(0, row, size[0], rows);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &binding, &[]);
        pass.draw(0..3, 0..1);
    }
}
