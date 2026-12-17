//! Retained north-up source minimap. No gameplay, file or graph ownership.
use crate::pipeline_builds::PipelineBuild as _;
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
pub const MAX_ROUTE_SEGMENTS: usize = sop_core::routing::SearchLimits::DIRECTIONS.line_points;
/// Full city police pool and the mission when another route is selected.
/// The marks have their own range after the complete route vertex allocation.
pub const MAX_DOTS:usize=1024+1;
#[repr(C)]
#[derive(Clone,Copy,Debug,bytemuck::Pod,bytemuck::Zeroable)]
pub struct Dot {
    pub offset:[f32;2],
    mission:f32,
    pad:[f32;3],
}
impl Dot {
    pub fn new(offset:[f32;2],mission:bool)->Self{
        Self{offset,mission:f32::from(mission),pad:[0.;3]}
    }
}
const _:()=assert!(size_of::<Dot>()==size_of::<RouteSegment>());
/// Exact retained buffers `Gpu::new` creates: road segments, route segments,
/// route view (32 B), panel uniform and three road-width uniforms (48 B each).
pub const GPU_BUFFER_BYTES: u64 = (MAX_SEGMENTS * size_of::<Segment>()
    + (MAX_ROUTE_SEGMENTS+MAX_DOTS) * size_of::<RouteSegment>()
    + 32
    + 4 * 48) as u64;
/// Exact retained R8 road-width unions (one byte a texel, one level each).
pub const GPU_TEXTURE_BYTES: u64 = 3 * MASK_SIZE as u64 * MASK_SIZE as u64;
/// Whole retained renderer minimap, for hosts that prepay it before creating
/// the renderer. `Gpu::status` reports the actual sizes it created.
pub const GPU_BYTES: u64 = GPU_BUFFER_BYTES + GPU_TEXTURE_BYTES;
/// Most one `update_navigation` call stages through `Queue::write_buffer`:
/// every street segment, every route segment, the route view, the three
/// road-width uniforms and the panel uniform. Never more than the buffers.
pub const QUEUE_BYTES: u64 = GPU_BUFFER_BYTES;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RouteSegment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub stations: [f32; 2],
}
#[derive(Clone, Copy)]
pub struct Route<'a> {
    pub owner: u64,
    pub revision: u64,
    pub segments: &'a [RouteSegment],
    pub offset: [f64; 2],
    pub station: f64,
    pub job: bool,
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
    pub touch: bool,
    /// Window scaling beyond the 2x Source street texture limit.
    pub magnification: f32,
    /// Actual actor position relative to retained layer centre, in metres.
    pub offset: [f32; 2],
    pub heading: f32,
    /// Actual job target minus the sampled actor, in world metres. Retaining
    /// metres makes independent capture DPR overrides reproject correctly.
    pub goal: Option<[f32; 2]>,
}
impl Frame {
    pub fn validate(self) -> Result<Self> {
        ensure!(self.width > 0 && self.height > 0, "minimap output extent");
        ensure!((0.5..=2.).contains(&self.dpr), "minimap pixel ratio");
        ensure!(self.magnification == 1. || self.dpr == 2. && self.magnification > 1.
            && (self.magnification * MASK_SIZE as f32).is_finite(), "minimap display scale");
        ensure!(
            self.offset.iter().all(|v| v.is_finite()) && self.heading.is_finite(),
            "minimap actor pose"
        );
        ensure!(
            self.goal.is_none_or(|p| p
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 16_777_216.)),
            "minimap job target"
        );
        Ok(self)
    }
    fn display_dpr(self) -> f32 { self.dpr * self.magnification }
    fn diameter(self) -> f32 { (SIZE * self.dpr).round() * self.magnification }
    // index.html reserves an extra 6 CSS pixels below touch controls.
    fn top(self) -> f32 {
        (if self.touch { 64. } else { 58. }) * self.display_dpr()
    }
    /// Same physical pixels as minimap.wgsl. The CSS disk excludes its shadow.
    pub fn contains_pixel(self, x: f64, y: f64) -> bool {
        if self.validate().is_err() || !(0.0..f64::from(self.width)).contains(&x)
            || !(0.0..f64::from(self.height)).contains(&y) { return false; }
        let r = self.diameter()*0.5;
        let cx = self.width as f32 - 12.*self.display_dpr()-r;
        let cy = self.top()+r;
        (x-f64::from(cx)).hypot(y-f64::from(cy)) <= f64::from(r)
    }
    /// Diagnostic mirror of the source projection performed in panel WGSL.
    /// Called only on an already validated retained frame for explicit status.
    fn goal_pixels(self) -> Option<[f32; 2]> {
        self.goal.map(|p| {
            let size = self.diameter();
            let scale = size / (2. * RADIUS as f32);
            let mut x = p[0] * scale;
            let mut y = -p[1] * scale;
            let d = x.hypot(y);
            let edge = size / 2. - 7. * self.display_dpr();
            if d > edge {
                x *= edge / d;
                y *= edge / d;
            }
            [x, y]
        })
    }
}
impl Layer<'_> {
    pub(crate) fn validate(self) -> Result<()> {
        self.validate_layout(MAX_SEGMENTS)?;
        Self::validate_points(self.segments)
    }
    pub(crate) fn validate_layout(self, limit: usize) -> Result<()> {
        ensure!(
            self.segments.len() <= limit,
            "minimap segment budget"
        );
        ensure!(
            self.ends[0] <= self.ends[1]
                && self.ends[1] <= self.ends[2]
                && self.ends[2] as usize == self.segments.len(),
            "minimap road groups"
        );
        Ok(())
    }
    pub(crate) fn validate_points(segments: &[Segment]) -> Result<()> {
        ensure!(
            segments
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
    goal: [f32; 4],
}
const _: () = assert!(size_of::<PanelUniform>() == 48);
pub(crate) struct Gpu {
    segments: wgpu::Buffer,
    masks: [wgpu::Texture; 3],
    views: [wgpu::TextureView; 3],
    mask_uniforms: [wgpu::Buffer; 3],
    mask_binds: [wgpu::BindGroup; 3],
    mask_pipeline: wgpu::RenderPipeline,
    panel_uniform: wgpu::Buffer,
    panel_bind: wgpu::BindGroup,
    panels: [[wgpu::RenderPipeline; 3]; 3],
    route_segments: wgpu::Buffer,
    route_uniform: wgpu::Buffer,
    route_bind: wgpu::BindGroup,
    route_pipelines: [wgpu::RenderPipeline; 3],
    route_stamp: Option<(u64, u64)>,
    route_count: u32,
    route_active: bool,
    dot_count:u32,
    target_job: bool,
    format: wgpu::TextureFormat,
    revision: Option<(u64, f32)>,
    frame: Option<Frame>,
    ends: [u32; 3],
    rebuilds: u64,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct GpuStatus {
    pub visible: bool,
    pub route_segments: u32,
    pub dots:u32,
    pub target_job: bool,
    pub segments: u32,
    pub rebuilds: u64,
    pub buffer_bytes: u64,
    pub texture_bytes: u64,
    /// Source panel-pixel position at the actual current output DPR.
    pub goal: Option<[f32; 2]>,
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
        let formats = [
            format,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ];
        let panels = ["panel_fragment", "panel_background", "panel_marks"]
            .map(|entry| formats.map(|f| panel_pipeline(device, &panel_layout, &shader, f, entry)));
        let (route_segments, route_uniform, route_bind, route_pipelines) =
            route_resources(device, formats);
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
            route_segments,
            route_uniform,
            route_bind,
            route_pipelines,
            route_stamp: None,
            route_count: 0,
            route_active: false,
            dot_count:0,
            target_job: true,
            format,
            revision: None,
            frame: None,
            ends: [0; 3],
            rebuilds: 0,
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_navigation(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: Option<Layer<'_>>,
        frame: Option<Frame>,
        route: Option<Route<'_>>,
        target_job: bool,
        dots:&[Dot],
    ) -> Result<(u64, u64)> {
        let Some(frame) = frame else {
            self.frame = None;
            return Ok((0, 0));
        };
        let frame = frame.validate()?;
        ensure!(dots.len()<=MAX_DOTS && dots.iter().all(|d| d.offset.into_iter().all(f32::is_finite)), "minimap dot bounds");
        let layer =
            layer.ok_or_else(|| anyhow::anyhow!("minimap frame has no retained streets"))?;
        if let Some(r) = route {
            ensure!(
                r.offset
                    .into_iter()
                    .chain([r.station])
                    .all(|x| x.is_finite() && x.abs() <= 16_777_216.),
                "minimap route frame"
            );
            if self.route_stamp != Some((r.owner, r.revision)) {
                r.validate()?;
            }
        }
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
        let active = route.is_some_and(|r| !r.segments.is_empty());
        if !dots.is_empty(){
            queue.write_buffer(&self.route_segments,(MAX_ROUTE_SEGMENTS*size_of::<RouteSegment>()) as u64,bytemuck::cast_slice(dots));
            bytes+=size_of_val(dots) as u64;
            calls+=1;
        }
        if let Some(r) = route
            && self.route_stamp != Some((r.owner, r.revision)) {
                if !r.segments.is_empty() {
                    queue.write_buffer(&self.route_segments, 0, bytemuck::cast_slice(r.segments));
                    bytes += std::mem::size_of_val(r.segments) as u64;
                    calls += 1;
                }
                self.route_stamp = Some((r.owner, r.revision));
                self.route_count = r.segments.len() as u32;
        }
        if active || !dots.is_empty(){
            queue.write_buffer(
                &self.route_uniform,
                0,
                bytemuck::cast_slice(&[
                    frame.width as f32,
                    frame.height as f32,
                    frame.display_dpr(),
                    frame.top(),
                    route.map_or(0.,|r|r.offset[0] as f32),
                    route.map_or(0.,|r|r.offset[1] as f32),
                    route.map_or(0.,|r|r.station as f32),
                    f32::from(route.is_some_and(|r|r.job)),
                ]),
            );
            bytes += 32;
            calls += 1;
        }
        if self.frame != Some(frame) || self.target_job != target_job {
            let (sin, cos) = frame.heading.sin_cos();
            let uniform = PanelUniform {
                extent: [
                    frame.width as f32,
                    frame.height as f32,
                    frame.display_dpr(),
                    frame.top(),
                ],
                layer: [frame.offset[0], frame.offset[1], cos, sin],
                goal: frame
                    .goal
                    .map_or([0.; 4], |p| [p[0], p[1], 1., f32::from(target_job)]),
            };
            queue.write_buffer(&self.panel_uniform, 0, bytemuck::bytes_of(&uniform));
            bytes += 48;
            calls += 1;
        }
        self.frame = Some(frame);
        self.route_active = active;
        self.dot_count=dots.len() as u32;
        self.target_job = target_job;
        Ok((bytes, calls))
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, format: wgpu::TextureFormat) -> u64 {
        if self.frame.is_none() {
            return 0;
        }
        let i = if format == self.format {
            0
        } else if format == wgpu::TextureFormat::Bgra8Unorm {
            1
        } else if format == wgpu::TextureFormat::Rgba8Unorm {
            2
        } else {
            return 0;
        };
        let overlay=self.route_active||self.dot_count!=0;
        pass.set_pipeline(&self.panels[usize::from(overlay)][i]);
        pass.set_bind_group(0, &self.panel_bind, &[]);
        pass.draw(0..4, 0..1);
        if overlay {
            pass.set_pipeline(&self.route_pipelines[i]);
            pass.set_bind_group(0, &self.route_bind, &[]);
            pass.set_vertex_buffer(0, self.route_segments.slice(..));
            if self.route_active {pass.draw(0..4, 0..self.route_count);}
            if self.dot_count!=0 {
                let first=MAX_ROUTE_SEGMENTS as u32;
                pass.draw(0..4,first..first+self.dot_count);
            }
            pass.set_pipeline(&self.panels[2][i]);
            pass.set_bind_group(0, &self.panel_bind, &[]);
            pass.draw(0..4, 0..1);
            2+u64::from(self.route_active)+u64::from(self.dot_count!=0)
        } else {
            1
        }
    }
    pub(super) fn hit(&self, extent: [u32;2], x:f64, y:f64) -> bool {
        self.frame.is_some_and(|f| [f.width,f.height]==extent && f.contains_pixel(x,y))
    }
    pub fn status(&self) -> GpuStatus {
        GpuStatus {
            visible: self.frame.is_some(),
            dots:if self.frame.is_some(){self.dot_count}else{0},
            route_segments: if self.route_active {
                self.route_count
            } else {
                0
            },
            target_job: self.target_job,
            segments: self.ends[2],
            rebuilds: self.rebuilds,
            buffer_bytes: self.route_segments.size()
                + self.route_uniform.size()
                + self.segments.size()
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
            goal: self.frame.and_then(Frame::goal_pixels),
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
    pipeline_inner(
        device,
        layout,
        shader,
        format,
        mask,
        if mask {
            "road_fragment"
        } else {
            "panel_fragment"
        },
    )
}
fn panel_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    entry: &str,
) -> wgpu::RenderPipeline {
    pipeline_inner(device, layout, shader, format, false, entry)
}
fn pipeline_inner(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    mask: bool,
    entry: &str,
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
    device.build_pipeline(&wgpu::RenderPipelineDescriptor {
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
            entry_point: Some(entry),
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

impl Route<'_> {
    fn validate(self) -> Result<()> {
        ensure!(
            self.segments.len() <= MAX_ROUTE_SEGMENTS
                && self
                    .offset
                    .into_iter()
                    .chain([self.station])
                    .all(|x| x.is_finite() && x.abs() <= 16_777_216.),
            "minimap route bounds"
        );
        ensure!(
            self.segments.iter().all(|s| s
                .a
                .into_iter()
                .chain(s.b)
                .chain(s.stations)
                .all(f32::is_finite)
                && s.stations[0] <= s.stations[1]),
            "minimap route points"
        );
        Ok(())
    }
}
fn route_resources(
    device: &wgpu::Device,
    formats: [wgpu::TextureFormat; 3],
) -> (
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::BindGroup,
    [wgpu::RenderPipeline; 3],
) {
    let segments = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("retained minimap route"),
        size: ((MAX_ROUTE_SEGMENTS+MAX_DOTS) * std::mem::size_of::<RouteSegment>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sampled minimap route view"),
        size: 32,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("minimap route"),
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
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("minimap route"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("minimap route"),
        source: wgpu::ShaderSource::Wgsl(
            include_str!("../../../shaders/minimap_route.wgsl").into(),
        ),
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("minimap route"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    const ATTR: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x2];
    let pipelines = formats.map(|format| {
        device.build_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("minimap route segments"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("first_dot", MAX_ROUTE_SEGMENTS as f64)],
                    ..Default::default()
                },
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("srgb_output", f64::from(format.is_srgb()))],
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
        })
    });
    (segments, uniform, bind, pipelines)
}

#[cfg(test)]
mod goal_tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "requires a Windows DX12 GPU and FXC"]
    fn dx12_display_rescale_reuses_capped_streets_and_reprojects_marks() {
        use crate::test_device::{dx12,ready};
        let r=dx12();
        let check=r.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut map=Gpu::new(&r.device,wgpu::TextureFormat::Bgra8Unorm);
        let layer=Layer{revision:1,segments:&[Segment{a:[0.,0.],b:[200.,20.]}],ends:[1;3]};
        let line=Route{owner:1,revision:1,segments:&[RouteSegment{
            a:[0.,0.],b:[200.,20.],stations:[0.,201.]}],offset:[0.;2],station:0.,job:false};
        for magnification in [1.,1.5,2.,1.] {
            let frame=Frame{width:2880,height:1920,dpr:2.,touch:true,magnification,
                offset:[0.;2],heading:0.,goal:Some([2200.,0.])};
            map.update_navigation(&r.device,&r.queue,Some(layer),Some(frame),Some(line),false,
                &[Dot::new([10.,30.],true)]).unwrap();
            let status=map.status();
            assert_eq!(status.rebuilds,1);
            assert_eq!(status.goal,Some([136.*magnification,0.]));
            assert_eq!((status.dots,status.route_segments),(1,1));
            assert!(map.hit([2880,1920],2880.-174.*f64::from(magnification),128.*f64::from(magnification)));
        }
        assert!(ready(check.pop()).is_none());
    }
    #[test]
    fn corner_map_hit_uses_published_disk_and_physical_pixels() {
        let f=Frame {width:960,height:640,dpr:1.,touch:false,magnification:1.,offset:[0.;2],heading:0.,goal:None};
        let touch=Frame{touch:true,..f};
        assert!(f.contains_pixel(873.,58.));
        assert!(!touch.contains_pixel(873.,58.));
        assert!(touch.contains_pixel(873.,214.));
        assert!(!f.contains_pixel(873.,214.));
        let fractional=Frame{dpr:1.75,..touch};
        assert_eq!((SIZE*fractional.dpr).round(),263.);
        assert!(fractional.contains_pixel(807.5,112.));
        assert!(!fractional.contains_pixel(807.5,111.99));
        let large=Frame{width:2880,height:1920,dpr:2.,magnification:1.5,goal:Some([2200.,0.]),..touch};
        assert_eq!(large.validate().unwrap().goal_pixels(),Some([204.,0.]));
        assert!(large.contains_pixel(2619.,192.));
        assert!(!large.contains_pixel(2619.,191.9));
        assert!(large.contains_pixel(2619.,642.));
        assert!(Frame{magnification:1.5,..f}.validate().is_err());
        assert!(Frame{magnification:f32::INFINITY,..large}.validate().is_err());
        assert!(f.contains_pixel(873.,133.));
        assert!(f.contains_pixel(948.,133.));
        assert!(!f.contains_pixel(948.1,133.));
        assert!(!f.contains_pixel(799.,59.));
        assert!(!f.contains_pixel(f64::NAN,133.));
        let scaled=Frame{dpr:1.25,..f};
        assert!(scaled.contains_pixel(851.,72.5));
        assert!(!scaled.contains_pixel(851.,72.49));
        assert!(!Frame{width:128,..f}.contains_pixel(-1.,133.));
    }
    #[test]
    fn source_goal_projection_clamps_north_up_and_reprojects_capture_dpr() {
        let frame = Frame {
            width: 960,
            height: 640,
            dpr: 1.,
            touch: false,
            magnification: 1.,
            offset: [0.; 2],
            heading: 0.,
            goal: Some([0., 0.]),
        };
        assert_eq!(frame.goal_pixels(), Some([0., 0.]));
        assert_eq!(
            Frame {
                goal: None,
                ..frame
            }
            .goal_pixels(),
            None
        );
        for (point, pixel) in [
            ([112., 0.], [15., 0.]),
            ([0., 112.], [0., -15.]),
            ([-5600., 0.], [-68., 0.]),
            ([0., -5600.], [0., 68.]),
        ] {
            let actual = Frame {
                goal: Some(point),
                ..frame
            }
            .goal_pixels()
            .unwrap();
            assert!((actual[0] - pixel[0]).abs() < 0.0001 && (actual[1] - pixel[1]).abs() < 0.0001);
        }
        let original = Frame {
            dpr: 2.,
            goal: Some([5600., 5600.]),
            ..frame
        };
        let at2 = original.goal_pixels().unwrap();
        let capture = Frame {
            dpr: 1.,
            ..original
        };
        let at1 = capture.goal_pixels().unwrap();
        assert_eq!(
            original.goal, capture.goal,
            "capture changes output DPR, never world goal"
        );
        assert!((at2[0].hypot(at2[1]) - 136.).abs() < 0.0001);
        assert!((at1[0].hypot(at1[1]) - 68.).abs() < 0.0001);
        assert!(at1[0] > 0. && at1[1] < 0.);
        let fractional = Frame {
            dpr: 1.25,
            goal: Some([5600., 0.]),
            ..frame
        };
        assert_eq!(fractional.goal_pixels(), Some([85.25, 0.]));
        assert_eq!(size_of::<PanelUniform>(), 48);
    }
    #[test]
    fn marks_and_route_share_a_valid_instanced_shader(){
        let m=wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/minimap_route.wgsl")).unwrap();
        use wgpu::naga::valid::*;
        Validator::new(ValidationFlags::all(),Capabilities::empty()).validate(&m).unwrap();
    }
    #[test]
    fn retained_invoice_is_the_created_resources() {
        // Gpu::new: 65,536 x 16 B roads, 8,192 x 24 B route, 32 B route view,
        // 48 B panel + 3 x 48 B widths; three 900 x 900 R8 masks.
        assert_eq!(size_of::<Segment>(), 16);
        assert_eq!(size_of::<RouteSegment>(), 24);
        assert_eq!(GPU_BUFFER_BYTES, 1_048_576 + 196_608 + 24_600 + 32 + 192);
        assert_eq!(GPU_TEXTURE_BYTES, 2_430_000);
        assert_eq!(GPU_BYTES, 3_700_008);
        const { assert!(QUEUE_BYTES <= GPU_BUFFER_BYTES); }
    }
}
