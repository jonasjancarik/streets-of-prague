//! Separate diagnostic alternatives. Never changes the candidate's scan/LOD path.
use super::*;
pub const WGSL: &str = include_str!("../../../shaders/building_stone_sampler_probe.wgsl");
pub const KINDS: [&str; 8] = [
    "sampler_uv",
    "sampler_default_grad",
    "sampler_coarse_grad",
    "sampler_fine_grad",
    "sampler_implicit",
    "sampler_default",
    "sampler_coarse",
    "sampler_fine",
];
pub struct Probe<'a> {
    kit: &'a ReadyStone,
    shared: &'a ReadyShared,
    pipelines: [wgpu::RenderPipeline; 8],
}
impl<'a> Probe<'a> {
    pub async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        kit: &'a ReadyStone,
        shared: &'a ReadyShared,
    ) -> Result<Self> {
        kit.check(owner, shared)?;
        validate_limits(&device.limits())?;
        validate_formats(adapter)?;
        loss.poll_and_check(device, owner)?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("explicit sampler counterfactuals only"),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", super::WGSL, WGSL).into()),
        });
        let layouts =
            std::array::from_fn::<_, 4, _>(|i| kit.pipelines[6].get_bind_group_layout(i as u32));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("same exact prepared kit bindings"),
            bind_group_layouts: &layouts.each_ref().map(Some),
            immediate_size: 0,
        });
        let a0 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 24,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 4,
            },
        ];
        let a1 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 16,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 32,
                shader_location: 5,
            },
        ];
        let vertex = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 44,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &a0,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 36,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &a1,
            }),
        ];
        let pipelines = std::array::from_fn(|i| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(KINDS[i]),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(KINDS[i]),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba32Float,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        finish(device, queue, loss, owner, validation, oom).await?;
        Ok(Self {
            kit,
            shared,
            pipelines,
        })
    }
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        owner: &Arc<()>,
        index: usize,
        kind: usize,
    ) -> Result<()> {
        self.kit.check(owner, self.shared)?;
        let wall = self.kit.walls.get(index).context("probe wall index")?;
        let b = wall
            .buffers
            .as_ref()
            .context("zero-stone packet has no sampler draw")?;
        let pipeline = self.pipelines.get(kind).context("probe variant")?;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.shared.camera_bind, &[]);
        pass.set_bind_group(1, &self.kit.material_bind, &[]);
        pass.set_bind_group(2, &self.kit.transform_bind, &[]);
        pass.set_bind_group(3, &self.shared.bind, &[]);
        pass.set_vertex_buffer(0, b[0].slice(..));
        pass.set_vertex_buffer(1, b[1].slice(..));
        pass.set_index_buffer(b[2].slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..wall.count, 0, 0..1);
        Ok(())
    }
}
