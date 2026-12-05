//! Source guns.ts meshes and LightFx search cone. Cosmetic packets only.
use super::*;
const COUNT: usize = 2 * sop_core::police::TRACERS + 2;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packet {
    model: [[f32; 4]; 4],
    inverse: [[f32; 4]; 4],
    colour: [f32; 4],
    data: [f32; 4],
    size: [f32; 4],
}
#[derive(Clone, Copy)]
pub struct Spot {
    pub origin: [f64; 3],
    pub target: [f64; 3],
    pub night: f64,
    pub murk: f64,
}
pub(super) struct Effects {
    storage: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipelines: [wgpu::RenderPipeline; 2],
    rows: Vec<Packet>,
    kinds: Vec<u32>,
}
pub(super) fn gpu_bytes() -> usize {
    COUNT * size_of::<Packet>()
}
pub(super) fn cpu_bytes() -> usize {
    size_of::<Effects>() + COUNT * (size_of::<Packet>() + size_of::<u32>())
}
pub fn shader() -> Result<String> {
    let source = source_shaders::atmosphere_shader(Family::World)?;
    let at = source
        .find("@vertex fn vs_main")
        .context("police FX atmosphere seam")?;
    Ok(format!(
        "{}\n{}",
        source[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        include_str!("police_air_fx.wgsl")
    ))
}
impl Effects {
    pub(super) fn prepare(
        r: &Renderer,
        shared: &wgpu::BindGroupLayout,
        samples: u32,
    ) -> Result<Self> {
        ensure!(
            gpu_bytes() as u64 <= r.device.limits().max_storage_buffer_binding_size,
            "police FX storage envelope"
        );
        let storage = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source 24 shots and actual searchlight"),
            size: gpu_bytes() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source police effects"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(gpu_bytes() as u64),
                    },
                    count: None,
                }],
            });
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source gun/searchlight rows"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: storage.as_entire_binding(),
            }],
        });
        let empty = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("police FX empty"),
                entries: &[],
            });
        let pipeline_layout = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source gun/searchlight"),
                bind_group_layouts: &[
                    Some(&r.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source guns/LightFx"),
            source: wgpu::ShaderSource::Wgsl(shader()?.into()),
        },r.shadow_quality());
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipelines = std::array::from_fn(|beam| {
            r.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Source additive guns/search cone"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_fx"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_fx"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: Some(additive),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: Some(if beam == 1 {
                            wgpu::Face::Front
                        } else {
                            wgpu::Face::Back
                        }),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        });
        Ok(Self {
            storage,
            bind,
            pipelines,
            rows: Vec::with_capacity(COUNT),
            kinds: Vec::with_capacity(COUNT),
        })
    }
    fn push(&mut self, model: glam::DMat4, colour: [f32; 4], kind: u32, data: f32, size: [f32; 3]) {
        self.rows.push(Packet {
            model: model.as_mat4().to_cols_array_2d(),
            inverse: model.inverse().as_mat4().to_cols_array_2d(),
            colour,
            data: [kind as f32, data, 0., 0.],
            size: [size[0], size[1], size[2], 0.],
        });
        self.kinds.push(kind);
    }
    pub(super) fn update(
        &mut self,
        queue: &wgpu::Queue,
        traces: &sop_core::police::Tracers,
        spot: Option<Spot>,
    ) -> Result<()> {
        if let Some(s) = spot {
            ensure!(
                s.origin
                    .into_iter()
                    .chain(s.target)
                    .chain([s.night, s.murk])
                    .all(f64::is_finite)
                    && (0. ..=1.).contains(&s.night)
                    && (0. ..=1.).contains(&s.murk),
                "actual same-frame police searchlight"
            );
        }
        self.rows.clear();
        self.kinds.clear();
        fn at(p: [f64; 3]) -> glam::DMat4 {
            glam::DMat4::from_translation(glam::DVec3::new(p[0], p[2], -p[1]))
        }
        for trace in traces.pictures() {
            if trace.streak > 0. {
                self.push(
                    at(trace.head)
                        * glam::DMat4::from_rotation_y(trace.heading)
                        * glam::DMat4::from_scale(glam::DVec3::new(trace.streak, 1., 0.12)),
                    [1.6, 1.3, 0.6, 1.],
                    0,
                    0.,
                    [1.; 3],
                );
            }
            if trace.flash > 0. {
                let radius = 0.25 + 0.35 * trace.flash;
                self.push(
                    at(trace.muzzle) * glam::DMat4::from_scale(glam::DVec3::splat(radius)),
                    [
                        (2. * trace.flash) as f32,
                        (1.6 * trace.flash) as f32,
                        (0.7 * trace.flash) as f32,
                        1.,
                    ],
                    1,
                    0.,
                    [1.; 3],
                );
            }
        }
        if let Some(s) = spot {
            fn linear(v: f64) -> f32 {
                if v <= 0.04045 {
                    (v / 12.92) as f32
                } else {
                    ((v + 0.055) / 1.055).powf(2.4) as f32
                }
            }
            let colour = [linear(1.), linear(243. / 255.), linear(214. / 255.)];
            self.push(
                at([s.target[0],s.target[1],s.target[2]+0.04]) * glam::DMat4::from_scale(glam::DVec3::new(9., 1., 9.)),
                [
                    linear(1.),
                    linear(241. / 255.),
                    linear(196. / 255.),
                    (0.18 * (1. - s.night)) as f32,
                ],
                2,
                0.,
                [1.; 3],
            );
            let dx = s.target[0] - s.origin[0];
            let dy = s.target[1] - s.origin[1];
            let up = s.origin[2] - s.target[2];
            let run = dx.hypot(dy);
            let length = run.hypot(up);
            if length > 0. {
                let model = at(s.origin)
                    * glam::DMat4::from_rotation_y(dy.atan2(dx))
                    * glam::DMat4::from_rotation_z(-up.atan2(run))
                    * glam::DMat4::from_scale(glam::DVec3::new(length, 9., 9.));
                let on = s.night * (0.1 + 0.9 * (s.murk * 1.6).min(1.));
                self.push(
                    model,
                    [colour[0] * 1.2, colour[1] * 1.2, colour[2] * 1.2, 1.],
                    3,
                    on as f32,
                    [length as f32, 9., 9.],
                );
            }
        }
        ensure!(
            self.rows.len() <= COUNT,
            "Source 24 tracer + one watching searchlight envelope"
        );
        if !self.rows.is_empty() {
            queue.write_buffer(&self.storage, 0, bytemuck::cast_slice(&self.rows));
        }
        Ok(())
    }
    pub(super) fn clear(&mut self) {
        self.rows.clear();
        self.kinds.clear();
    }
    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        pass.set_bind_group(1, &self.bind, &[]);
        for (row, &kind) in self.kinds.iter().enumerate() {
            pass.set_pipeline(&self.pipelines[usize::from(kind == 3)]);
            let vertices = match kind {
                0 => 6,
                1 => 36,
                2 => 144,
                _ => 384,
            };
            pass.draw(0..vertices, row as u32..row as u32 + 1);
            stats.actor_draws += 1;
            stats.triangles += u64::from(vertices) / 3;
        }
    }
}
