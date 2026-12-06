//! Source Basic chevron ribbon input. No graph, ground or movement owner.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(Gpu; pipeline; owner,samples=>{owner.samples=samples;});
use anyhow::{Result, ensure};
pub const MAX_VERTICES: usize = 32768;
pub const MAX_INDICES: usize = 98304;
const SHADER: &str = include_str!("../../../shaders/navigation_route.wgsl");
/// Progress uniform: also the most one frame stages when geometry is unchanged.
pub const UNIFORM_BYTES: u64 = 16;
/// Exact retained buffers `Gpu::new` creates (vertices, indices, uniform),
/// for hosts that prepay the ribbon before preparing it.
pub const GPU_BYTES: u64 =
    (MAX_VERTICES * std::mem::size_of::<Vertex>() + MAX_INDICES * 4) as u64 + UNIFORM_BYTES;
/// Retained renderer headers of a prepared ribbon (kit plus the layout handles
/// its bind group/pipeline keep referenced).
pub const RETAINED_CPU_BYTES: usize = std::mem::size_of::<Option<Gpu>>()
    + std::mem::size_of::<wgpu::BindGroupLayout>()
    + std::mem::size_of::<wgpu::PipelineLayout>();
/// Cold preparation only: shader source copies and the transient module.
pub const COLD_CPU_BYTES: usize = 3 * SHADER.len() + std::mem::size_of::<wgpu::ShaderModule>();
/// Queue bytes one `update_navigation_route` call stages for `geometry`
/// against the currently uploaded stamp (`status`): the changed vertex and
/// index arrays, plus the progress uniform written on every visible call.
pub fn staged_bytes(status: Option<Status>, geometry: Option<Geometry<'_>>) -> u64 {
    let Some(g) = geometry else { return 0 };
    let uploaded = status.and_then(|s| s.owner.zip(s.revision));
    let changed = uploaded != Some((g.owner, g.revision));
    UNIFORM_BYTES
        + if changed {
            (std::mem::size_of_val(g.vertices) + std::mem::size_of_val(g.indices)) as u64
        } else {
            0
        }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub station: f32,
}
#[derive(Clone, Copy)]
pub struct Geometry<'a> {
    pub owner: u64,
    pub revision: u64,
    pub vertices: &'a [Vertex],
    pub indices: &'a [u32],
}
impl Geometry<'_> {
    pub fn validate(self) -> Result<()> {
        ensure!(
            self.vertices.len() <= MAX_VERTICES
                && self.indices.len() <= MAX_INDICES
                && self.indices.len().is_multiple_of(3),
            "route geometry bounds"
        );
        ensure!(
            self.vertices.iter().all(|v| v
                .position
                .into_iter()
                .chain(v.uv)
                .chain([v.station])
                .all(f32::is_finite))
                && self
                    .indices
                    .iter()
                    .all(|i| (*i as usize) < self.vertices.len()),
            "route geometry numbers"
        );
        Ok(())
    }
}
#[derive(Clone, Copy)]
pub struct Frame {
    pub station: f64,
    pub arrow_offset: f64,
    pub job: bool,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    values: [f32; 4],
}
pub(crate) struct Gpu {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    stamp: Option<(u64, u64)>,
    count: u32,
    visible: bool,
    samples: u32,
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub visible: bool,
    pub indices: u32,
    pub buffer_bytes: u64,
    pub owner: Option<u64>,
    pub revision: Option<u64>,
}
impl Gpu {
    pub fn new(r: &crate::Renderer, samples: u32) -> Self {
        let buffer = |label, size, usage| {
            r.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let vertices = buffer(
            "retained actual route ribbon",
            (MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64,
            wgpu::BufferUsages::VERTEX,
        );
        let indices = buffer(
            "retained actual route triangles",
            (MAX_INDICES * 4) as u64,
            wgpu::BufferUsages::INDEX,
        );
        let uniform = buffer("source route progress", 16, wgpu::BufferUsages::UNIFORM);
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("source route progress"),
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
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source route progress"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source Satnav ribbon"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        },r.shadow_quality());
        let pl = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("source route"),
                bind_group_layouts: &[Some(&r.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        const ATTR: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Float32];
        let pipeline = crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source unlit Satnav ribbon"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 24,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTR,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: -4,
                        slope_scale: -4.,
                        clamp: 0.,
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            });
        Self {
            vertices,
            indices,
            uniform,
            bind,
            pipeline,
            stamp: None,
            count: 0,
            visible: false,
            samples,
        }
    }
    /// The ribbon is shown this frame (Source mesh.visible).
    pub(crate) fn visible(&self) -> bool {
        self.visible
    }
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        geometry: Option<Geometry<'_>>,
        frame: Option<Frame>,
    ) -> Result<(u64, u64)> {
        let (Some(g), Some(f)) = (geometry, frame) else {
            self.visible = false;
            return Ok((0, 0));
        };
        ensure!(
            [f.station, f.arrow_offset].into_iter().all(f64::is_finite),
            "route frame numbers"
        );
        let changed = self.stamp != Some((g.owner, g.revision));
        if changed {
            g.validate()?;
        }
        let (mut bytes, mut calls) = (0, 0);
        if changed {
            if !g.vertices.is_empty() {
                queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(g.vertices));
                bytes += std::mem::size_of_val(g.vertices) as u64;
                calls += 1;
            }
            if !g.indices.is_empty() {
                queue.write_buffer(&self.indices, 0, bytemuck::cast_slice(g.indices));
                bytes += std::mem::size_of_val(g.indices) as u64;
                calls += 1;
            }
            self.stamp = Some((g.owner, g.revision));
            self.count = g.indices.len() as u32;
        }
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&Uniform {
                values: [
                    f.station as f32,
                    f.arrow_offset as f32,
                    f32::from(f.job),
                    0.,
                ],
            }),
        );
        bytes += 16;
        calls += 1;
        self.visible = true;
        Ok((bytes, calls))
    }
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        samples: u32,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if self.visible && self.count > 0 && self.samples == samples {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
            stats.navigation_route_draws += 1;
            stats.triangles += u64::from(self.count) / 3;
        }
    }
    pub fn status(&self) -> Status {
        Status {
            visible: self.visible,
            indices: self.count,
            buffer_bytes: self.vertices.size() + self.indices.size() + self.uniform.size(),
            owner: self.stamp.map(|s| s.0),
            revision: self.stamp.map(|s| s.1),
        }
    }
}
impl crate::Renderer {
    /// Explicit cold preparation for hosts that fund the ribbon before it
    /// exists (the browser). Native keeps creating it on its first route.
    pub fn prepare_navigation_route(&mut self) -> Result<()> {
        if self.navigation_route.is_some() {
            return Ok(());
        }
        let samples = self
            .source_scene
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("route needs installed Source scene"))?
            .sample_count();
        self.navigation_route = Some(Gpu::new(self, samples));
        Ok(())
    }
    pub fn update_navigation_route(
        &mut self,
        geometry: Option<Geometry<'_>>,
        frame: Option<Frame>,
    ) -> Result<()> {
        // The frame's own indicator publication follows; never a stale one.
        self.hide_navigation_indicators();
        if self.navigation_route.is_none() && geometry.is_none() {
            return Ok(());
        }
        if self.navigation_route.is_none() {
            let samples = self
                .source_scene
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("route needs installed Source scene"))?
                .sample_count();
            self.navigation_route = Some(Gpu::new(self, samples));
        }
        let (bytes, calls) =
            self.navigation_route
                .as_mut()
                .unwrap()
                .update(&self.queue, geometry, frame)?;
        let mut uploads = self.uploads.lock().unwrap();
        uploads.0 += bytes;
        uploads.1 += calls;
        Ok(())
    }
    pub fn navigation_route_status(&self) -> Option<Status> {
        self.navigation_route.as_ref().map(Gpu::status)
    }
}
