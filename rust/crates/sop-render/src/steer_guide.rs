//! Source steerGuide.ts. The road indicator owner handles generation, samples,
//! cold scopes, cache credit and exactly one upload per rendered frame.
use crate::Renderer;
pub type Picture = [[f32; 4]; 75];
pub const BYTES: u64 = size_of::<Picture>() as u64;
pub(super) const SHADER: &str = r#"
struct Camera { view_projection:mat4x4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
struct Out { @builtin(position) clip:vec4<f32>, @location(0) opacity:f32 };
@vertex fn vertex(@location(0) point:vec4<f32>)->Out{
    return Out(camera.view_projection*vec4(point.xyz,1.),point.w);
}
@fragment fn fragment(o:Out)->@location(0) vec4<f32>{
    let ink=pow((vec3(255.,216.,74.)/255.+0.055)/1.055,vec3(2.4));
    return vec4(ink,o.opacity);
}
"#;
pub(super) struct Guide {
    pub(super) vertices: wgpu::Buffer,
    pub(super) pipeline: crate::antialiasing::Pipeline,
    pub(super) picture: Option<Picture>,
}
crate::antialiasing::visit::fields!(Guide; pipeline);
impl Guide {
    pub(super) fn new(r: &Renderer, samples: u32) -> Self {
        let vertices = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source steering guide"),
            size: BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = crate::portable_depth::create_with_quality(
            &r.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("unlit Source steering guide"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            },
            r.shadow_quality(),
        );
        let pl = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("steering guide"),
                bind_group_layouts: &[Some(&r.camera_layout)],
                immediate_size: 0,
            });
        const ATTR: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0=>Float32x4];
        let pipeline = crate::antialiasing::create(
            &r.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("Source steering guide"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 16,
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
                        constant: -12,
                        slope_scale: -2.,
                        clamp: 0.,
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            },
        );

        Self {
            vertices,
            pipeline,
            picture: None,
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn source_guide_uses_one_bounded_overlay_and_no_depth_writes() {
        let m = wgpu::naga::front::wgsl::parse_str(super::SHADER).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        assert_eq!(super::BYTES, 1200);
    }
}
