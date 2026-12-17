//! Source Figures stand-in shares the exact accepted instance stream. It is
//! only a directional-map caster; visible people and lamp casters stay intact.
use crate::pipeline_builds::PipelineBuild as _;
use super::*;
pub(crate) const WGSL: &str = r#"
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>}
@group(0) @binding(0) var<uniform> camera:Camera;
struct SimplePerson {model:mat4x4<f32>,rows:vec4<u32>,blend:vec4<f32>,skin:vec4<f32>,shirt:vec4<f32>,trousers:vec4<f32>,hair:vec4<f32>}
@group(1) @binding(0) var<storage,read> people:array<SimplePerson>;
@vertex fn vs_people_shadow(@location(0) position:vec3<f32>,@builtin(instance_index) index:u32)->@builtin(position) vec4<f32>{
 let p=people[index];let local=position*min(1.,p.skin.w/length(p.model[0].xyz));
 return camera.view_projection*p.model*vec4(local,1.);
}
"#;
pub(super) struct Proxy {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
}
impl Proxy {
    pub fn new(
        r: &Renderer,
        layout: &wgpu::BindGroupLayout,
        shape: &sop_world::models::figure_parts::ShadowShape,
    ) -> Self {
        let vertices = r
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source FigureKit stand-in vertices"),
                contents: bytemuck::cast_slice(&shape.positions),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = r
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source FigureKit stand-in eight faces"),
                contents: bytemuck::cast_slice(&shape.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let module = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Source FigureKit stand-in sun caster"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let pipeline_layout = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source stand-in same people instance binding"),
                bind_group_layouts: &[Some(&r.camera_layout), Some(layout)],
                immediate_size: 0,
            });
        const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0=>Float32x3];
        let pipeline = r
            .device
            .build_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Source FigureKit simple sun shadow"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_people_shadow"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 12,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    // Three reverses a one-sided material for its shadow pass.
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
        Self {
            vertices,
            indices,
            pipeline,
        }
    }
    pub fn draw<'a>(
        &'a self,
        people: &'a ReadySimplePeople,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
    ) {
        p.set_pipeline(&self.pipeline);
        p.set_bind_group(1, &people.bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.draw_indexed(0..24, 0, 0..people.frame.status.visible as u32);
        stats.actor_draws += 1;
        stats.simple_person_draws += 1;
        stats.simple_person_instances += people.frame.status.visible as u64;
        stats.triangles += 8 * people.frame.status.visible as u64;
    }
}
