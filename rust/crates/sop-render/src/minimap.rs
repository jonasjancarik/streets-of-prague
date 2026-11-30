//! Retained north-up source minimap. No gameplay, file or graph ownership.
use anyhow::{Result, ensure};
use std::mem::size_of;
pub const RADIUS: f64 = 560.;
pub const SIZE: f32 = 150.;
pub const LAYER_SIZE: f32 = SIZE * 3.;
pub const MAX_SEGMENTS: usize = 65_536;
pub const MASK_SIZE: u32 = 900;
pub const WIDTHS: [f32; 3] = [1.5, 2.4, 3.2];
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Segment {
    /// Source raw street points in metres relative to the retained layer centre.
    pub a: [f32; 2],
    pub b: [f32; 2],
}
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    pub revision: u64,
    pub segments: &'a [Segment],
    /// Cumulative ends, thin roads first; stable source order inside each group.
    pub ends: [u32; 3],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub dpr: f32,
    /// Actual actor position relative to retained layer centre, in metres.
    pub offset: [f32; 2],
    pub heading: f32,
}
impl Frame {
    pub fn validate(self) -> Result<Self> {
        ensure!(self.width > 0 && self.height > 0, "minimap output extent");
        ensure!((0.5..=2.).contains(&self.dpr), "minimap pixel ratio");
        ensure!(
            self.offset.iter().all(|v| v.is_finite()) && self.heading.is_finite(),
            "minimap actor pose"
        );
        Ok(self)
    }
}
impl Layer<'_> {
    fn validate(self) -> Result<()> {
        ensure!(
            self.segments.len() <= MAX_SEGMENTS,
            "minimap segment budget"
        );
        ensure!(
            self.ends[0] <= self.ends[1]
                && self.ends[1] <= self.ends[2]
                && self.ends[2] as usize == self.segments.len(),
            "minimap road groups"
        );
        ensure!(
            self.segments
                .iter()
                .all(|s| s.a.iter().chain(&s.b).all(|p| p.is_finite())),
            "minimap street point"
        );
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct PanelUniform {
    extent: [f32; 4],
    layer: [f32; 4],
    tone: [f32; 4],
}
pub(crate) struct Gpu {
    segments: wgpu::Buffer,
    masks: [wgpu::Texture; 3],
    views: [wgpu::TextureView; 3],
    mask_uniforms: [wgpu::Buffer; 3],
    mask_binds: [wgpu::BindGroup; 3],
    mask_pipeline: wgpu::RenderPipeline,
    panel_uniform: wgpu::Buffer,
    panel_bind: wgpu::BindGroup,
    panels: [wgpu::RenderPipeline; 3],
    format: wgpu::TextureFormat,
    revision: Option<(u64, f32)>,
    frame: Option<Frame>,
    ends: [u32; 3],
    rebuilds: u64,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct GpuStatus {
    pub visible: bool,
    pub segments: u32,
    pub rebuilds: u64,
    pub buffer_bytes: u64,
    pub texture_bytes: u64,
}
impl Gpu {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let uniform = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let mask_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("minimap road parameters"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let mask_uniforms = std::array::from_fn(|_| uniform("minimap road width"));
        let mask_binds = std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("minimap road parameters"),
                layout: &mask_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: mask_uniforms[i].as_entire_binding(),
                }],
            })
        });
        let masks = std::array::from_fn(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("retained minimap road union"),
                size: wgpu::Extent3d {
                    width: MASK_SIZE,
                    height: MASK_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let views = std::array::from_fn(|i| masks[i].create_view(&Default::default()));
        let panel_uniform = uniform("minimap actor and extent");
        let panel_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("minimap picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                texture_entry(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("minimap source picture filtering"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let panel_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("minimap picture"),
            layout: &panel_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: panel_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("source minimap"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/minimap.wgsl").into()),
        });
        let mask_pipeline = pipeline(
            device,
            &mask_layout,
            &shader,
            wgpu::TextureFormat::R8Unorm,
            true,
        );
        let panels = [
            format,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .map(|f| pipeline(device, &panel_layout, &shader, f, false));
        let segments = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained minimap roads"),
            size: (MAX_SEGMENTS * size_of::<Segment>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            segments,
            masks,
            views,
            mask_uniforms,
            mask_binds,
            mask_pipeline,
            panel_uniform,
            panel_bind,
            panels,
            format,
            revision: None,
            frame: None,
            ends: [0; 3],
            rebuilds: 0,
        }
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: Option<Layer<'_>>,
        frame: Option<Frame>,
    ) -> Result<(u64, u64)> {
        let Some(frame) = frame else {
            self.frame = None;
            return Ok((0, 0));
        };
        let frame = frame.validate()?;
        let layer =
            layer.ok_or_else(|| anyhow::anyhow!("minimap frame has no retained streets"))?;
        let mut bytes = 0;
        let mut calls = 0;
        if self.revision != Some((layer.revision, frame.dpr)) {
            layer.validate()?;
            if !layer.segments.is_empty() {
                queue.write_buffer(&self.segments, 0, bytemuck::cast_slice(layer.segments));
                bytes += (std::mem::size_of_val(layer.segments)) as u64;
                calls += 1;
            }
            let size = (SIZE * frame.dpr).round() * 3.;
            for (i, width) in WIDTHS.iter().enumerate() {
                queue.write_buffer(
                    &self.mask_uniforms[i],
                    0,
                    bytemuck::cast_slice(&[
                        (SIZE * frame.dpr).round() / (2. * RADIUS as f32),
                        width * frame.dpr,
                        size,
                        MASK_SIZE as f32,
                    ]),
                );
                bytes += 16;
                calls += 1;
            }
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("prepare retained minimap road picture"),
            });
            let mut start = 0;
            for i in 0..3 {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("minimap road width union"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.views[i],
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
                pass.set_viewport(0., 0., size, size, 0., 1.);
                pass.set_scissor_rect(0, 0, size as u32, size as u32);
                pass.set_pipeline(&self.mask_pipeline);
                pass.set_bind_group(0, &self.mask_binds[i], &[]);
                pass.set_vertex_buffer(0, self.segments.slice(..));
                pass.draw(0..4, start..layer.ends[i]);
                start = layer.ends[i];
            }
            queue.submit([encoder.finish()]);
            self.revision = Some((layer.revision, frame.dpr));
            self.ends = layer.ends;
            self.rebuilds += 1;
        }
        if self.frame != Some(frame) {
            let (sin, cos) = frame.heading.sin_cos();
            let uniform = PanelUniform {
                extent: [
                    frame.width as f32,
                    frame.height as f32,
                    frame.dpr,
                    (SIZE * frame.dpr).round() * 3.,
                ],
                layer: [frame.offset[0], frame.offset[1], cos, sin],
                tone: [0.; 4],
            };
            queue.write_buffer(&self.panel_uniform, 0, bytemuck::bytes_of(&uniform));
            bytes += 48;
            calls += 1;
        }
        self.frame = Some(frame);
        Ok((bytes, calls))
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, format: wgpu::TextureFormat) -> bool {
        if self.frame.is_none() {
            return false;
        }
        let i = if format == self.format {
            0
        } else if format == wgpu::TextureFormat::Bgra8Unorm {
            1
        } else if format == wgpu::TextureFormat::Rgba8Unorm {
            2
        } else {
            return false;
        };
        pass.set_pipeline(&self.panels[i]);
        pass.set_bind_group(0, &self.panel_bind, &[]);
        pass.draw(0..4, 0..1);
        true
    }
    pub fn status(&self) -> GpuStatus {
        GpuStatus {
            visible: self.frame.is_some(),
            segments: self.ends[2],
            rebuilds: self.rebuilds,
            buffer_bytes: self.segments.size()
                + self.panel_uniform.size()
                + self
                    .mask_uniforms
                    .iter()
                    .map(wgpu::Buffer::size)
                    .sum::<u64>(),
            texture_bytes: self
                .masks
                .iter()
                .map(|t| u64::from(t.width()) * u64::from(t.height()))
                .sum(),
        }
    }
}
fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    mask: bool,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("minimap retained pipeline"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let blend = if mask {
        let max = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        wgpu::BlendState {
            color: max,
            alpha: max,
        }
    } else {
        wgpu::BlendState::ALPHA_BLENDING
    };
    let vertex = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Segment>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2],
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("minimap"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(if mask { "road_vertex" } else { "panel_vertex" }),
            compilation_options: Default::default(),
            buffers: if mask { &vertex } else { &[] },
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if mask {
                "road_fragment"
            } else {
                "panel_fragment"
            }),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("srgb_output", if format.is_srgb() { 1. } else { 0. })],
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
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
    })
}
