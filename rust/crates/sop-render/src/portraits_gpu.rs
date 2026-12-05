//! GPU residency for the Source picker portraits (see `portraits`). Created only
//! while the native start screen holds; dropped with it. Nothing here reads
//! files or decides what is shown.
use crate::portraits::{
    ATLAS, ATLAS_LEVELS, GPU_BYTES, HEAD, INSTANCE_BYTES, Instance, Kind, LARGE_HEIGHT,
    LARGE_WIDTH, Quad, Rgba, SLOTS, Status, pack,
};
use anyhow::{Result, ensure};

pub struct Gpu {
    atlas: wgpu::Texture,
    large: wgpu::Texture,
    instances: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    count: u32,
    /// Last published quads and extent: unchanged frames upload nothing.
    quads: Vec<Quad>,
    extent: (u32, u32),
    staging: Vec<Instance>,
    heads: u16,
    large_resident: Option<u8>,
    uploads: u64,
    upload_bytes: u64,
    rebuilds: u64,
}
fn texture(
    device: &wgpu::Device,
    label: &'static str,
    (width, height): (u32, u32),
    levels: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn write(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    origin: (u32, u32),
    width: u32,
    height: u32,
    pixels: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d {
                x: origin.0,
                y: origin.1,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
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
}
impl Gpu {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Result<Self> {
        ensure!(
            device.limits().max_texture_dimension_2d >= ATLAS,
            "portrait atlas needs {ATLAS} texture dimension"
        );
        let atlas = texture(device, "Source picker heads", (ATLAS, ATLAS), ATLAS_LEVELS);
        let large = texture(
            device,
            "Source picker large portrait",
            (LARGE_WIDTH, LARGE_HEIGHT),
            1,
        );
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source picker portrait quads"),
            size: INSTANCE_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source picker portraits"),
            entries: &[
                entry(0),
                entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // One level: minification is the shader's footprint taps.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source picker portraits"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (atlas_view, large_view) = (
            atlas.create_view(&Default::default()),
            large.create_view(&Default::default()),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source picker portraits"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&large_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Source picker portraits"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Source picker portraits"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Source picker portraits"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32, 4 => Float32, 5 => Float32
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("srgb_output", if format.is_srgb() { 1. } else { 0. })],
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            atlas,
            large,
            instances,
            bind,
            pipeline,
            count: 0,
            quads: Vec::with_capacity(crate::portraits::MAX_QUADS),
            extent: (0, 0),
            staging: Vec::with_capacity(crate::portraits::MAX_QUADS),
            heads: 0,
            large_resident: None,
            uploads: 0,
            upload_bytes: 0,
            rebuilds: 0,
        })
    }
    /// AVATARS head `n` into its atlas slot. Returns bytes.
    pub fn upload_head(&mut self, queue: &wgpu::Queue, n: u8, head: &Rgba) -> Result<u64> {
        ensure!(n < SLOTS, "portrait head {n} is not in the cast");
        let [l] = head.levels.as_slice() else {
            anyhow::bail!("portrait head has one level");
        };
        ensure!(
            head.kind == Kind::Head
                && (l.width, l.height) == (HEAD, HEAD)
                && l.pixels.len() == crate::portraits::HEAD_CPU_BYTES,
            "portrait head extent"
        );
        let origin = (u32::from(n % 4) * HEAD, u32::from(n / 4) * HEAD);
        write(queue, &self.atlas, 0, origin, HEAD, HEAD, &l.pixels);
        self.heads |= 1 << n;
        self.uploads += 1;
        self.upload_bytes += l.pixels.len() as u64;
        Ok(l.pixels.len() as u64)
    }
    /// The one in view, replacing the previous large portrait in place.
    pub fn upload_large(&mut self, queue: &wgpu::Queue, n: u8, large: &Rgba) -> Result<u64> {
        ensure!(n < SLOTS, "portrait {n} is not in the cast");
        let [l] = large.levels.as_slice() else {
            anyhow::bail!("large portrait has one level");
        };
        ensure!(
            large.kind == Kind::Large
                && (l.width, l.height) == (LARGE_WIDTH, LARGE_HEIGHT)
                && l.pixels.len() == crate::portraits::LARGE_CPU_BYTES,
            "large portrait extent"
        );
        write(queue, &self.large, 0, (0, 0), l.width, l.height, &l.pixels);
        self.large_resident = Some(n);
        self.uploads += 1;
        self.upload_bytes += l.pixels.len() as u64;
        Ok(l.pixels.len() as u64)
    }
    /// Publish the host's quads. A picture that is not resident is refused
    /// atomically (the previous quads stay); unchanged input uploads nothing.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        quads: &[Quad],
        width: u32,
        height: u32,
    ) -> Result<u64> {
        if self.extent == (width, height) && self.quads == quads {
            return Ok(0);
        }
        for q in quads {
            match q.fill {
                crate::portraits::Fill::Head(n) => ensure!(
                    n < SLOTS && self.heads & (1 << n) != 0,
                    "portrait head {n} is not resident"
                ),
                crate::portraits::Fill::Large => {
                    ensure!(
                        self.large_resident.is_some(),
                        "no large portrait is resident"
                    )
                }
                crate::portraits::Fill::Solid => {}
            }
        }
        pack(quads, width, height, &mut self.staging)?;
        if !self.staging.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        self.count = self.staging.len() as u32;
        self.quads.clear();
        self.quads.extend_from_slice(quads);
        self.extent = (width, height);
        self.rebuilds += 1;
        let bytes = std::mem::size_of_val(self.staging.as_slice()) as u64;
        self.upload_bytes += bytes;
        Ok(bytes)
    }
    pub fn visible(&self) -> bool {
        self.count > 0
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> u64 {
        if self.count == 0 {
            return 0;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..4, 0..self.count);
        1
    }
    pub fn status(&self) -> Status {
        Status {
            heads: self.heads,
            large: self.large_resident,
            quads: self.count,
            uploads: self.uploads,
            upload_bytes: self.upload_bytes,
            rebuilds: self.rebuilds,
            texture_bytes: self.texture_bytes(),
            buffer_bytes: self.instances.size(),
        }
    }
    /// From the live descriptors (one level, four bytes per texel each), so
    /// the invoice can never drift from what was created.
    pub fn texture_bytes(&self) -> u64 {
        let bytes = |t: &wgpu::Texture| {
            debug_assert_eq!(t.mip_level_count(), ATLAS_LEVELS);
            u64::from(t.width()) * u64::from(t.height()) * 4
        };
        let total = bytes(&self.atlas) + bytes(&self.large);
        debug_assert_eq!(total + self.instances.size(), GPU_BYTES);
        total
    }
}
pub const WGSL: &str = include_str!("../../../shaders/portraits.wgsl");
