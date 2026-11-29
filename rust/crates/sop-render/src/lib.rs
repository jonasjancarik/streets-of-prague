//! GPU resources and draw submission only; no filesystem, windows or simulation.
use anyhow::{Context, Result};
use sop_core::Camera;
use sop_world::{Mesh, Vertex};
use wgpu::util::DeviceExt;
pub mod actors;
mod hud;
use actors::{Actor, Pose};
pub mod capabilities;
use capabilities::{Capabilities, Profile};

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
    pub capabilities: Capabilities,
    pipeline: wgpu::RenderPipeline,
    camera: wgpu::Buffer,
    bind: wgpu::BindGroup,
    vertices: Vec<(wgpu::Buffer, u32)>,
    pub vertex_count: u32,
    pub format: wgpu::TextureFormat,
    camera_layout: wgpu::BindGroupLayout,
    actor_pipeline: Option<wgpu::RenderPipeline>,
    actors: Vec<Actor>,
    avatar_visible: bool,
    hud: Option<Hud>,
}
struct Hud {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    count: u32,
    cache: (Vec<String>, u32, u32),
}
impl Renderer {
    pub async fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        mesh: &Mesh,
        profile: Profile,
    ) -> Result<Self> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .context("no compatible GPU adapter")?;
        tracing::info!(info=?adapter.get_info(), "GPU adapter");
        let capabilities = Capabilities::inspect(&adapter, profile);
        tracing::info!(
            ?capabilities,
            "GPU capability profile (optional features not enabled)"
        );
        let (device, queue) = adapter
            .request_device(&capabilities.device_descriptor())
            .await
            .context("GPU device creation")?;
        device.on_uncaptured_error(std::sync::Arc::new(|error| {
            tracing::error!(%error, "uncaptured GPU error");
        }));
        let format = surface
            .map(|s| {
                s.get_capabilities(&adapter)
                    .formats
                    .into_iter()
                    .find(|f| f.is_srgb())
                    .unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb)
            })
            .unwrap_or(wgpu::TextureFormat::Rgba8UnormSrgb);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera"),
            contents: bytemuck::cast_slice(&[[0_f32; 16]]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/mesh.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("coloured mesh"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
            })] },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(), multiview_mask: None, cache: None,
        });
        if let Some(error) = scope.pop().await {
            anyhow::bail!("mesh pipeline validation: {error}");
        }
        let vertex_count = u32::try_from(mesh.vertices.len()).context("too many vertices")?;
        // Bound individual uploads even when a preloaded scene exceeds portable limits.
        let chunk_vertices = ((device.limits().max_buffer_size.min(64 * 1024 * 1024) as usize
            / std::mem::size_of::<Vertex>())
            / 3)
            * 3;
        anyhow::ensure!(
            chunk_vertices > 0,
            "GPU buffer limit cannot hold one triangle"
        );
        let vertices = mesh
            .vertices
            .chunks(chunk_vertices)
            .map(|vertices| {
                (
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("retained terrain and IPR batch"),
                        contents: bytemuck::cast_slice(vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    vertices.len() as u32,
                )
            })
            .collect();
        Ok(Self {
            device,
            queue,
            adapter,
            capabilities,
            pipeline,
            camera,
            bind,
            vertices,
            vertex_count,
            format,
            camera_layout: layout,
            actor_pipeline: None,
            actors: Vec::new(),
            avatar_visible: true,
            hud: None,
        })
    }
    pub async fn prepare_foreground(
        &mut self,
        avatar: &sop_world::models::Model,
        car: &sop_world::models::Model,
    ) -> Result<()> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("actor"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("actor"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("actor.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../../../shaders/actor.wgsl").into(),
                ),
            });
        self.actor_pipeline = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("foreground"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Actor::layout())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            },
        ));
        self.actors = vec![
            Actor::new(&self.device, &layout, avatar),
            Actor::new(&self.device, &layout, car),
        ];
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("HUD"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/hud.wgsl").into()),
            });
        let pipeline=self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("MVP HUD"),layout:None,vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs_main"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<Vertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3]})]},fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs_main"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None});
        let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained HUD vertices"),
            size: 4 * 1024 * 1024,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.hud = Some(Hud {
            pipeline,
            vertices,
            count: 0,
            cache: (Vec::new(), 0, 0),
        });
        if let Some(error) = scope.pop().await {
            anyhow::bail!("foreground pipeline validation: {error}");
        }
        Ok(())
    }
    pub fn pose(&mut self, index: usize, pose: &Pose) {
        if let Some(actor) = self.actors.get(index) {
            self.queue
                .write_buffer(&actor.pose, 0, bytemuck::bytes_of(pose));
        }
    }
    pub fn avatar_visible(&mut self, visible: bool) {
        self.avatar_visible = visible;
    }
    pub fn hud(&mut self, lines: &[String], width: u32, height: u32) {
        let Some(hud) = &mut self.hud else {
            return;
        };
        if hud.cache.0 == lines && hud.cache.1 == width && hud.cache.2 == height {
            return;
        }
        let vertices = hud::vertices(lines, width, height);
        if std::mem::size_of_val(vertices.as_slice()) > 4 * 1024 * 1024 {
            return;
        }
        self.queue
            .write_buffer(&hud.vertices, 0, bytemuck::cast_slice(&vertices));
        hud.count = vertices.len() as u32;
        hud.cache = (lines.to_vec(), width, height);
    }
    pub fn texture(&self, width: u32, height: u32, depth: bool) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if depth { "depth" } else { "capture" }),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if depth {
                wgpu::TextureFormat::Depth32Float
            } else {
                self.format
            },
            usage: if depth {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
            },
            view_formats: &[],
        })
    }
    pub fn draw(
        &self,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        camera: Camera,
        width: u32,
        height: u32,
    ) {
        self.queue.write_buffer(
            &self.camera,
            0,
            bytemuck::cast_slice(&camera.matrix(width as f32 / height as f32)),
        );
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Prague tile"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.38,
                            g: 0.55,
                            b: 0.72,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            for (vertices, count) in &self.vertices {
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.draw(0..*count, 0..1);
            }
            if let Some(pipeline) = &self.actor_pipeline {
                pass.set_pipeline(pipeline);
                for (index, actor) in self.actors.iter().enumerate() {
                    if index == 0 && !self.avatar_visible {
                        continue;
                    }
                    pass.set_bind_group(1, &actor.bind, &[]);
                    pass.set_vertex_buffer(0, actor.vertices.slice(..));
                    pass.set_index_buffer(actor.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..actor.count, 0, 0..1);
                }
            }
        }
        if let Some(hud) = &self.hud {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HUD"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&hud.pipeline);
            pass.set_vertex_buffer(0, hud.vertices.slice(..));
            pass.draw(0..hud.count, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
