//! Native lab only. SamG-Coder/solstice 7f12a9e7, MIT (see upstream/LICENSE).
//! Keep the game's material passes and feed Solstice's screen probes before bloom.
use glam::{DMat4, DVec3};
use std::sync::Mutex;
use wgpu::{BindingResource as Resource, TextureView as View, *};

const LEVELS: u32 = 6;
const COMMON: &str = concat!(
    include_str!("upstream/math.wgsl"),
    "\n",
    include_str!("frame.wgsl"),
    "\n",
    include_str!("upstream/probe_common.wgsl"),
    "\n"
);

struct Stage {
    pipeline: ComputePipeline,
    group: BindGroup,
    size: [u32; 2],
}

impl Stage {
    fn run(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1);
    }
}

fn bind(device: &Device, layout: &BindGroupLayout, items: &[(u32, Resource<'_>)]) -> BindGroup {
    let entries: Vec<_> = items
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Solstice"),
        layout,
        entries: &entries,
    })
}
fn tex(v: &View) -> Resource<'_> {
    Resource::TextureView(v)
}
fn shader(device: &Device, source: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Solstice"),
        source: ShaderSource::Wgsl(source.into()),
    })
}

#[derive(Default)]
struct History {
    index: u32,
    previous: DMat4,
    eye: DVec3,
    last: Option<std::time::Instant>,
}

pub(super) struct Gi {
    uniform: Buffer,
    stages: Vec<Stage>,
    integrate: [Stage; 2],
    resolve: RenderPipeline,
    output: [BindGroup; 2],
    history: Mutex<History>,
    size: [u32; 2],
}

impl Gi {
    pub(super) fn new(
        device: &Device,
        size: [u32; 2],
        samples: u32,
        depth: &View,
        color: &View,
    ) -> Self {
        let uniform = device.create_buffer(&BufferDescriptor {
            label: Some("Solstice frame"),
            size: 240,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let make = |[width, height]: [u32; 2], format, mip_level_count| {
            device.create_texture(&TextureDescriptor {
                label: Some("Solstice probes"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            })
        };
        let single = |size, format| make(size, format, 1).create_view(&Default::default());
        let pad = 1 << (LEVELS - 1);
        let padded = size.map(|x| x.next_multiple_of(pad));
        let pyramid = make(padded, TextureFormat::R32Float, LEVELS);
        let mip = |base_mip_level| {
            pyramid.create_view(&TextureViewDescriptor {
                base_mip_level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let full = pyramid.create_view(&Default::default());
        let normal = single(size, TextureFormat::Rgba16Float);
        let grid = size.map(|v| v.div_ceil(16));
        let rays = grid.map(|v| v * 8);
        let traced = single(rays, TextureFormat::Rgba16Float);
        let probes = || {
            device.create_buffer(&BufferDescriptor {
                label: Some("Solstice SH"),
                size: u64::from(grid[0]) * u64::from(grid[1]) * 11 * 16,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let (a, b) = (probes(), probes());
        let stage = |module: &ShaderModule, name: &str, size, items: &[(u32, Resource<'_>)]| {
            let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            });
            let group = bind(device, &pipeline.get_bind_group_layout(0), items);
            Stage {
                pipeline,
                group,
                size,
            }
        };
        let module = |body: &str| {
            shader(
                device,
                &format!(
                    "{COMMON}\n{}",
                    body.lines()
                        .filter(|l| !l.starts_with("#include"))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            )
        };
        let mut prepare = include_str!("prepare.wgsl").to_owned();
        if samples > 1 {
            prepare = prepare.replace("texture_depth_2d", "texture_depth_multisampled_2d");
        }
        let mut stages = vec![stage(
            &module(&prepare),
            "prepare",
            padded,
            &[
                (0, tex(depth)),
                (1, tex(&mip(0))),
                (2, tex(&normal)),
                (8, uniform.as_entire_binding()),
            ],
        )];
        let reduce = shader(device, include_str!("upstream/depth_pyramid.wgsl"));
        for i in 1..LEVELS {
            stages.push(stage(
                &reduce,
                "reduce",
                padded.map(|x| x >> i),
                &[(0, tex(&mip(i - 1))), (1, tex(&mip(i)))],
            ));
        }
        let trace = module(concat!(
            include_str!("upstream/screen_trace.wgsl"),
            "\n",
            include_str!("trace.wgsl")
        ));
        stages.push(stage(
            &trace,
            "trace",
            rays,
            &[
                (0, tex(&normal)),
                (1, tex(&full)),
                (2, tex(color)),
                (3, tex(&traced)),
                (8, uniform.as_entire_binding()),
            ],
        ));
        let project = module(include_str!("upstream/probe_project.wgsl"));
        stages.push(stage(
            &project,
            "project",
            grid,
            &[
                (0, tex(&normal)),
                (1, tex(&mip(0))),
                (2, tex(&traced)),
                (4, a.as_entire_binding()),
                (8, uniform.as_entire_binding()),
            ],
        ));
        for (name, input, output) in [("filter_spatial", &a, &b), ("filter_wide", &b, &a)] {
            stages.push(stage(
                &project,
                name,
                grid,
                &[
                    (3, input.as_entire_binding()),
                    (4, output.as_entire_binding()),
                    (8, uniform.as_entire_binding()),
                ],
            ));
        }
        let light = [0, 1].map(|_| single(size, TextureFormat::Rgba16Float));
        let distances = [0, 1].map(|_| single(size, TextureFormat::R32Float));
        let integrate_shader = module(&include_str!("upstream/probe_integrate.wgsl").replace(
            "textureLoad(motion_tex, pixel, 0).xy",
            "textureLoad(motion_tex, pixel, 0).zw",
        ));
        let integrate = [0usize, 1].map(|i| {
            stage(
                &integrate_shader,
                "main",
                size,
                &[
                    (0, tex(&normal)),
                    (1, tex(&mip(0))),
                    (2, tex(&normal)),
                    (3, tex(&light[1 - i])),
                    (4, a.as_entire_binding()),
                    (5, tex(&light[i])),
                    (6, tex(&distances[1 - i])),
                    (7, tex(&distances[i])),
                    (8, uniform.as_entire_binding()),
                ],
            )
        });
        let module = shader(device, include_str!("resolve.wgsl"));
        let resolve = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Solstice indirect diffuse"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("resolve"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    write_mask: ColorWrites::COLOR,
                    blend: Some(BlendState {
                        color: BlendComponent {
                            src_factor: BlendFactor::Dst,
                            dst_factor: BlendFactor::Zero,
                            operation: BlendOperation::Add,
                        },
                        alpha: BlendComponent::REPLACE,
                    }),
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let output =
            light.map(|v| bind(device, &resolve.get_bind_group_layout(0), &[(0, tex(&v))]));
        tracing::info!(?size, samples, "Solstice screen GI active");
        Self {
            uniform,
            stages,
            integrate,
            resolve,
            output,
            history: Mutex::default(),
            size,
        }
    }

    pub(super) fn draw(
        &self,
        encoder: &mut CommandEncoder,
        queue: &Queue,
        camera: sop_core::Camera,
        aspect: f32,
        color: &View,
    ) {
        let now = std::time::Instant::now();
        let mut h = self.history.lock().unwrap();
        let eye = DVec3::from(camera.eye);
        let delta = eye - h.eye;
        let dt = h
            .last
            .map_or(1. / 60., |t| now.saturating_duration_since(t).as_secs_f32());
        if dt > 0.25 || delta.length() > 3. {
            h.index = 0;
        }
        let (_, mut view) = camera.matrices(aspect);
        view.w_axis = glam::DVec4::W;
        let vp = DMat4::perspective_infinite_reverse_rh(
            camera.fov.to_radians(),
            aspect as f64,
            camera.near,
        ) * view;
        let prev = if h.index == 0 {
            vp
        } else {
            h.previous * DMat4::from_translation(delta)
        };
        let mut data = [0f32; 60];
        for (dst, m) in data.chunks_exact_mut(16).zip([vp, vp.inverse(), prev]) {
            dst.copy_from_slice(&m.as_mat4().to_cols_array());
        }
        let [w, height] = self.size.map(|x| x as f32);
        data[51..58].copy_from_slice(&[
            camera.near as f32,
            w,
            height,
            1. / w,
            1. / height,
            f32::from_bits(h.index),
            dt,
        ]);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        let i = (h.index % 2) as usize;
        *h = History {
            index: h.index.wrapping_add(1),
            eye,
            previous: vp,
            last: Some(now),
        };
        for stage in &self.stages {
            stage.run(encoder);
        }
        self.integrate[i].run(encoder);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Solstice HDR composite"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &self.output[i], &[]);
        pass.draw(0..3, 0..1);
    }
}
