//! Shared Source Canvas mip updater; fixed retained arrays for v2 residency.
use crate::pipeline_builds::PipelineBuild as _;
use crate::{Renderer, building_plaster_mips};
use anyhow::{Result, ensure};
use sop_world::models::stop_signs::{PreparedStopSigns, Texture, TextureRole};
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub struct Textures {
    pub _textures: [wgpu::Texture; 3],
    pub views: [wgpu::TextureView; 3],
    pub layers: Vec<u32>,
    pub bytes: u64,
    updater: Updater,
}
struct Updater {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    no_flip: wgpu::Buffer,
}
impl Updater {
    fn new(device: &wgpu::Device) -> Self {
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

        Self {
            layout,
            pipeline,
            sampler,
            no_flip,
        }
    }
    fn upload(
        &self,
        device:&wgpu::Device,
        queue:&wgpu::Queue,
        texture: &wgpu::Texture,
        layer: u32,
        t: &Texture,
        encoder: &mut wgpu::CommandEncoder,
    ) {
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
            &t.rgba,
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
impl Textures {
    pub fn upload(
        &self,
        r: &Renderer,
        group: usize,
        layer: u32,
        t: &Texture,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<()> {
        ensure!(
            group < 2 && t.rgba.len() == t.width as usize * t.height as usize * 4,
            "stop image upload dimensions"
        );
        self.updater
            .upload(&r.device,&r.queue, &self._textures[group], layer, t, encoder);
        Ok(())
    }
}
pub fn prepare(
    device:&wgpu::Device,
    queue:&wgpu::Queue,
    source: &PreparedStopSigns,
    encoder: &mut wgpu::CommandEncoder,
) -> Result<Textures> {
    let mut groups: [Vec<usize>; 3] = std::array::from_fn(|_| Vec::new());
    for role in [
        TextureRole::BusDistant,
        TextureRole::Print,
        TextureRole::Label,
        TextureRole::BusIcon,
    ] {
        for (i, t) in source.textures().iter().enumerate() {
            if t.role == role {
                groups[match role {
                    TextureRole::BusDistant | TextureRole::Print => 0,
                    TextureRole::Label => 1,
                    _ => 2,
                }]
                .push(i);
            }
        }
    }
    ensure!(
        if source.residency() {
            matches!(groups[0].len(),1|2) && groups[1].is_empty() && groups[2].len() == groups[0].len()
        } else {
            groups[0].len() == source.signs().len() + 1
                && !groups[1].is_empty()
                && groups[1].len() <= 8
                && groups[2].len() == 1
        },
        "source stop array groups"
    );
    let capacities = source
        .array_capacities()
        .unwrap_or_else(|| std::array::from_fn(|n| groups[n].len()));
    let dims = [(320, 1024), (256, 48), (64, 64)];
    let textures = std::array::from_fn(|g| {
        let (w, h) = dims[g];
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("retained Source stop Canvas slots"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: capacities[g] as u32,
            },
            mip_level_count: 32 - w.max(h).leading_zeros(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: building_plaster_mips::USAGES,
            view_formats: &[],
        })
    });
    let updater = Updater::new(device);
    let mut layers = vec![0; source.textures().len()];
    for (g, ids) in groups.iter().enumerate() {
        for (layer, &id) in ids.iter().enumerate() {
            // Layer zero is the bus fallback. Keep all paid print slots at
            // 1..=PRINT_SLOTS and put the tram fallback in the final layer.
            let layer = if source.residency() && g == 0 && layer == 1 { capacities[0]-1 } else { layer };
            layers[id] = layer as u32;
            updater.upload(
                device,queue,
                &textures[g],
                layer as u32,
                &source.textures()[id],
                encoder,
            );
        }
    }
    let views = std::array::from_fn(|i| {
        textures[i].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    });
    Ok(Textures {
        _textures: textures,
        views,
        layers,
        bytes: source.gpu_texture_bytes(),
        updater,
    })
}
