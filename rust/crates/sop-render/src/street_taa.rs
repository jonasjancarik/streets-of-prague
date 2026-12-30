//! Street-level temporal AA. Each surface owns its own history.
//! Two RGBA16F targets store scene-linear colour and linear view depth.
use glam::{DMat4, DVec3};
use sop_core::Camera;
use std::sync::Mutex;
use wgpu::*;

const UNIFORM: u64 = 144;
pub(super) fn bytes(size: [u32; 2]) -> u64 {
    if crate::graphics_mode::street_taa() {
        u64::from(size[0]) * u64::from(size[1]) * 16 + UNIFORM
    } else {
        0
    }
}

#[derive(Default)]
struct State {
    last: Option<Camera>,
    write: usize,
}

pub(super) struct Temporal {
    resolve: RenderPipeline,
    present: RenderPipeline,
    frame: Buffer,
    history: [TextureView; 2],
    read: [BindGroup; 2],
    show: [BindGroup; 2],
    state: Mutex<State>,
}

fn shader(samples: u32) -> String {
    let source = include_str!("street_taa.wgsl");
    if samples > 1 {
        source.replace("texture_depth_2d", "texture_depth_multisampled_2d")
    } else {
        source.to_owned()
    }
}

fn vp(cam: Camera, aspect: f32) -> DMat4 {
    // Match the rounded matrix the vertex shader actually used.
    DMat4::from_cols_array_2d(&cam.matrix(aspect).map(|row| row.map(f64::from)))
}

fn continuous(a: Camera, b: Camera) -> bool {
    let forward = |c: Camera| (DVec3::from(c.target) - DVec3::from(c.eye)).normalize_or_zero();
    DVec3::from(a.eye).distance_squared(b.eye.into()) < 2.25
        && forward(a).dot(forward(b)) > 0.96
        && (a.fov - b.fov).abs() < 2.
}

impl Temporal {
    pub(super) fn new(
        device: &Device,
        size: [u32; 2],
        samples: u32,
        scene: &TextureView,
        depth: &TextureView,
    ) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Street temporal resolve"),
            source: ShaderSource::Wgsl(shader(samples).into()),
        });
        let pipeline = |name: &'static str, write_mask| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(name),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        write_mask,
                        blend: None,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let resolve = pipeline("resolve", ColorWrites::ALL);
        let present = pipeline("present", ColorWrites::COLOR);
        let frame = device.create_buffer(&BufferDescriptor {
            label: Some("Street reprojection"),
            size: UNIFORM,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let history = std::array::from_fn(|_| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("Street temporal colour + depth"),
                    size: Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: crate::source_scene::SCENE_FORMAT,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bind = |pipe: &RenderPipeline, entries: &[BindGroupEntry]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Street temporal inputs"),
                layout: &pipe.get_bind_group_layout(0),
                entries,
            })
        };
        let read = std::array::from_fn(|i| {
            bind(
                &resolve,
                &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(scene),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(depth),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(&history[1 - i]),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::Sampler(&sampler),
                    },
                    BindGroupEntry {
                        binding: 4,
                        resource: frame.as_entire_binding(),
                    },
                ],
            )
        });
        let show = std::array::from_fn(|i| {
            bind(
                &present,
                &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&history[i]),
                }],
            )
        });
        tracing::info!(?size, samples, "Street temporal AA enabled");
        Self {
            resolve,
            present,
            frame,
            history,
            read,
            show,
            state: Mutex::default(),
        }
    }

    pub(super) fn draw(
        &self,
        encoder: &mut CommandEncoder,
        queue: &Queue,
        camera: Option<Camera>,
        aspect: f32,
        scene: &TextureView,
        stats: &mut crate::DrawStats,
    ) {
        let mut state = self.state.lock().unwrap();
        let old = std::mem::replace(&mut state.last, camera);
        let Some(camera) = camera else { return };
        let previous = old.filter(|&o| continuous(camera, o));
        let inv = vp(camera, aspect).inverse();
        let reproject = vp(previous.unwrap_or(camera), aspect) * inv;
        let relative = DMat4::from_translation(-DVec3::from(camera.eye)) * inv;
        let mut data = [0f32; 36];
        data[..16].copy_from_slice(&reproject.as_mat4().to_cols_array());
        data[16..32].copy_from_slice(&relative.as_mat4().to_cols_array());
        data[32] = if previous.is_some() { 1. } else { 0. };
        queue.write_buffer(&self.frame, 0, bytemuck::cast_slice(&data));
        stats.upload_bytes += UNIFORM;
        stats.upload_calls += 1;
        let i = state.write;
        for (view, pipe, group, load) in [
            (
                &self.history[i],
                &self.resolve,
                &self.read[i],
                LoadOp::Clear(Color::TRANSPARENT),
            ),
            (scene, &self.present, &self.show[i], LoadOp::Load),
        ] {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Street temporal AA"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load,
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        // Native HDR readback uses post_passes to identify bloom targets.
        stats.street_temporal_passes += 2;
        state.write = 1 - i;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn street_temporal_depth_variants() {
        for samples in [1, 4] {
            let code = shader(samples);
            let m = naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
        }
    }
    #[test]
    fn street_temporal_rejects_cuts() {
        let c = Camera {
            eye: [0., 1.7, 0.],
            target: [0., 1.7, -1.],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.2,
        };
        assert!(continuous(c, c));
        assert!(!continuous(
            c,
            Camera {
                target: [1., 1.7, 0.],
                ..c
            }
        ));
        assert!(!continuous(
            c,
            Camera {
                eye: [0., 40., 0.],
                ..c
            }
        ));
        assert!(!continuous(c, Camera { fov: 40., ..c }));
    }
}
