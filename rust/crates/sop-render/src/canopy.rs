//! One fixed foreground canopy, prepared even while hidden. No deployment assets.
use crate::pipeline_builds::PipelineBuild as _;
use crate::Renderer;
use anyhow::{Result, ensure};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CanopyUniform {
    pub model: [[f32; 4]; 4],
    pub normal: [[f32; 4]; 3],
}
impl CanopyUniform {
    /// Final body*canopy-scale matrix, independent of the figure's base scale.
    pub fn new(model: [[f32; 4]; 4]) -> Result<Self> {
        let m = model;
        ensure!(
            m.iter().flatten().all(|v| v.is_finite()),
            "nonfinite canopy matrix"
        );
        // Normal columns are cofactors divided by the full linear determinant.
        // This preserves inverse-transpose semantics even under inflation scale.
        let a = [m[0][0], m[0][1], m[0][2]];
        let b = [m[1][0], m[1][1], m[1][2]];
        let c = [m[2][0], m[2][1], m[2][2]];
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let bc = cross(b, c);
        let det = a[0] * bc[0] + a[1] * bc[1] + a[2] * bc[2];
        ensure!(det.is_finite() && det != 0., "singular canopy matrix");
        let normal =
            [bc, cross(c, a), cross(a, b)].map(|v| [v[0] / det, v[1] / det, v[2] / det, 0.]);
        ensure!(
            normal.iter().flatten().all(|v| v.is_finite()),
            "invalid canopy normal matrix"
        );
        ensure!(
            model[0][3] == 0. && model[1][3] == 0. && model[2][3] == 0. && model[3][3] == 1.,
            "canopy matrix must be affine"
        );
        Ok(Self { model, normal })
    }
}
pub(super) struct Canopy {
    pub visible: bool,
    pub wing: wgpu::Buffer,
    pub cords: wgpu::Buffer,
    pub pose: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
    pub layout: wgpu::BindGroupLayout,
    pub pipelines: [wgpu::RenderPipeline; 2],
}
impl Renderer {
    pub async fn prepare_canopy(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(self.canopy.is_none(), "canopy already prepared");
        let started = web_time::Instant::now();
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let geometry = sop_world::models::Parachute::new();
        let upload = |label, vertices: &[sop_world::Vertex]| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        };
        let wing = upload("retained source canopy wing", &geometry.wing);
        let cords = upload("retained source canopy cords", &geometry.cords);
        let pose = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("retained canopy transform"),
                contents: bytemuck::bytes_of(&CanopyUniform {
                    model: [
                        [1., 0., 0., 0.],
                        [0., 1., 0., 0.],
                        [0., 0., 1., 0.],
                        [0., 0., 0., 1.],
                    ],
                    normal: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("retained canopy pose layout"),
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
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained canopy pose"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pose.as_entire_binding(),
            }],
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("canopy"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let shader = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("canopy.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../../../shaders/canopy.wgsl").into(),
                ),
            },self.shadow_quality());
        let pipelines=[false,true].map(|cords|self.device.build_pipeline(&wgpu::RenderPipelineDescriptor {
            label:Some(if cords {"source canopy unlit cords"}else{"source canopy double-sided wing"}),layout:Some(&pipeline_layout),
            vertex:wgpu::VertexState {module:&shader,entry_point:Some("vs_main"),compilation_options:Default::default(),
                buffers:&[Some(wgpu::VertexBufferLayout {array_stride:std::mem::size_of::<sop_world::Vertex>() as u64,
                    step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3]})]},
            fragment:Some(wgpu::FragmentState {module:&shader,entry_point:Some(if cords {"fs_cords"}else{"fs_wing"}),compilation_options:Default::default(),
                targets:&[Some(wgpu::ColorTargetState {format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),
            primitive:wgpu::PrimitiveState {topology:if cords {wgpu::PrimitiveTopology::LineList}else{wgpu::PrimitiveTopology::TriangleList},cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState {format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(true),depth_compare:Some(wgpu::CompareFunction::Less),stencil:Default::default(),bias:Default::default()}),
            multisample:Default::default(),multiview_mask:None,cache:None,
        }));
        if let Some(error) = scope.pop().await {
            anyhow::bail!("canopy preparation: {error}");
        }
        self.canopy = Some(Canopy {
            visible: false,
            wing,
            cords,
            pose,
            bind,
            layout,
            pipelines,
        });
        self.source_generation = generation;
        self.preparation_ms.push((
            "canopy_resources_cpu",
            started.elapsed().as_secs_f64() * 1000.,
        ));
        Ok(())
    }
    /// No lazy resources, geometry, transitions or heap work on valid updates.
    pub fn canopy_pose(&mut self, model: Option<[[f32; 4]; 4]>) -> Result<()> {
        let Some(canopy) = &mut self.canopy else {
            ensure!(model.is_none(), "prepare canopy before deployment");
            return Ok(());
        };
        if let Some(model) = model {
            let uniform = CanopyUniform::new(model)?;
            self.queue
                .write_buffer(&canopy.pose, 0, bytemuck::bytes_of(&uniform));
            canopy.visible = true;
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += std::mem::size_of::<CanopyUniform>() as u64;
                u.1 += 1;
            }
        } else {
            canopy.visible = false;
        }
        Ok(())
    }
    pub fn canopy_prepared(&self) -> bool {
        self.canopy.is_some()
    }
    pub fn retained_canopy_buffer_bytes(&self) -> u64 {
        self.canopy
            .as_ref()
            .map_or(0, |c| c.wing.size() + c.cords.size() + c.pose.size())
    }
}
