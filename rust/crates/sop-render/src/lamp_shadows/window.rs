//! Resolve the nearest open shop's moving casters into the unused right
//! portion of the emissive atlas. No additional material texture bindings.
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use glam::{Mat4, Vec3};
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct View {
    camera: CameraUniform,
    ground: [f32; 4],
}
impl View {
    pub fn new(eye: Vec3, normal: Vec3, center: Vec3, floor: f32) -> Self {
        let view = Mat4::look_to_rh(eye, (normal - Vec3::Y * 0.65).normalize(), Vec3::Y);
        let projection = Mat4::perspective_rh(98f32.to_radians(), 2., 0.08, 12.);
        Self {
            camera: CameraUniform {
                view_projection: (projection * view).to_cols_array_2d(),
                eye: eye.extend(1.).to_array(),
            },
            ground: [center.x, floor, center.z, eye.distance(center)],
        }
    }
    pub fn distance(self) -> f32 {
        self.ground[3]
    }
}

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 512;
pub(crate) const GPU_BYTES: u64 =
    WIDTH as u64 * HEIGHT as u64 * 4 + std::mem::size_of::<View>() as u64;

pub(crate) struct Shadow {
    camera: Buffer,
    bind: BindGroup,
    depth: TextureView,
    resolve: RenderPipeline,
    inputs: BindGroup,
    frames: AtomicU64,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_view_projects_blocker_before_pavement() {
        let eye = Vec3::new(223., 45., -107.);
        for normal in [Vec3::X, -Vec3::Z, Vec3::new(0.6, 0., 0.8)] {
            let v = View::new(eye, normal, eye + normal * 3., 43.);
            let matrix = Mat4::from_cols_array_2d(&v.camera.view_projection);
            let ground = eye + normal * 3. - Vec3::Y * 2.;
            let receiver = matrix.project_point3(ground);
            let caster = matrix.project_point3(eye.lerp(ground, 0.5));
            assert!(receiver.x.abs() < 1. && receiver.y.abs() < 1.);
            assert!(0. < caster.z && caster.z < receiver.z && receiver.z < 1.);
            assert!(caster.truncate().distance(receiver.truncate()) < 0.0001);
        }
    }

    #[test]
    fn window_filter_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(include_str!("window.wgsl")).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}

impl Shadow {
    pub fn new(device: &Device, layout: &BindGroupLayout) -> Self {
        let camera = device.create_buffer(&BufferDescriptor {
            label: Some("Shop window camera"),
            size: std::mem::size_of::<View>() as u64,
            mapped_at_creation: false,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Shop caster camera"),
            layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let depth = device
            .create_texture(&TextureDescriptor {
                label: Some("Shop caster depth"),
                size: Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Depth32Float,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let module = device.create_shader_module(include_wgsl!("window.wgsl"));
        let resolve = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Shop pavement visibility"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(TextureFormat::Rgba16Float.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let inputs = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Shop depth resolve"),
            layout: &resolve.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&depth),
                },
            ],
        });
        Self {
            camera,
            bind,
            depth,
            resolve,
            inputs,
            frames: AtomicU64::new(0),
        }
    }
}

impl Renderer {
    pub(super) fn encode_window_shadow(
        &self,
        encoder: &mut CommandEncoder,
        stats: &mut DrawStats,
    ) -> anyhow::Result<()> {
        let Some(shared) = &self.shared_atmosphere else {
            return Ok(());
        };
        let maps = &shared.lamps;
        let (Some(shadow), Some(view)) = (&maps.window_shadow, maps.window_view) else {
            return Ok(());
        };
        let source = self.source_scene.as_ref().unwrap();
        self.queue
            .write_buffer(&shadow.camera, 0, bytemuck::bytes_of(&view));
        stats.upload_calls += 1;
        stats.upload_bytes += std::mem::size_of::<View>() as u64;
        let mut d = DrawStats::default();
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Shop window casters"),
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &shadow.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &shadow.bind, &[]);
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            pass.set_bind_group(3, &shared.shadow_bind, &[]);
            self.draw_lamp_casters(&mut pass, &mut d, view.camera.view_projection)?;
            macro_rules! prop {
                ($body:block) => {{
                    pass.set_bind_group(1, &source.empty, &[]);
                    pass.set_bind_group(2, &source.empty, &[]);
                    pass.set_bind_group(3, &shared.shadow_bind, &[]);
                    $body
                }};
            }
            prop!({
                if let Some(b) = &self.furniture_bins {
                    b.draw_sun_shadow(&mut pass, &mut d);
                }
            });
            prop!({
                if let Some(b) = &self.furniture_benches {
                    b.draw_sun_shadow(&mut pass, &mut d);
                    if let Some(bins) = &self.furniture_bins {
                        bins.draw_solids(&mut pass, &b.status(), &mut d, true);
                    }
                }
            });
            prop!({
                if let Some(b) = &self.ground_bags {
                    b.draw_sun_shadow(&mut pass, &mut d, true);
                }
            });
            prop!({
                if let Some(b) = &self.refuse_bins {
                    b.draw(&mut pass, &mut d, true);
                }
            });
            prop!({
                if let Some(b) = &self.stop_signs {
                    b.draw_sun_shadow(&mut pass, &mut d, true, false);
                }
            });
        }
        let atlas = maps.textures[2].create_view(&TextureViewDescriptor {
            base_mip_level: 1,
            mip_level_count: Some(1),
            ..Default::default()
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Shop shadow filter"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &atlas,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        // High has a 256-square mip. The left 128 columns hold voxels
        // and incident light, so only the right half is available.
        pass.set_viewport(128., 0., 128., 256., 0., 1.);
        pass.set_scissor_rect(128, 0, 128, 256);
        pass.set_pipeline(&shadow.resolve);
        pass.set_bind_group(0, &shadow.inputs, &[]);
        pass.draw(0..3, 0..1);
        let frame = shadow.frames.fetch_add(1, Ordering::Relaxed);
        if frame % 120 == 0 {
            tracing::info!(
                frame,
                cycles = d.city_cycle_draws,
                people = d.city_avatar_draws,
                actors = d.actor_draws,
                benches = d.furniture_bench_draws,
                "Window shadow drawn"
            );
        }
        Ok(())
    }
}
