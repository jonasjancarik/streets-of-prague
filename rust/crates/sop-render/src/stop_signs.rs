//! Retained actual standing StopSign families. Placement and post/falling-body
//! ownership stay with native world/gameplay; this bank does no I/O or glyphs.
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_core::Camera;
use sop_world::models::{ModelIdentity, stop_signs::PreparedStopSigns};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
mod mips;
mod shader;
pub use shader::shader;
pub const MAX_VISIBLE: usize = 8;
#[derive(Clone, Copy)]
pub struct Instance {
    pub key: u32,
    /// Actual BusStops pavement/ground root T(x,height,-y), without heading.
    pub root: [[f32; 4]; 4],
    pub angle: f64,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    rotation: [f32; 2],
    printed: u32,
    label: u32,
}
const _: () = assert!(size_of::<Packed>() == 80);
#[derive(Clone, Copy)]
struct Key {
    key: u32,
    printed: u32,
    label: u32,
}
#[derive(Clone, Copy)]
struct Tagged {
    pose: Packed,
    depth: f64,
    order: usize,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub printed: usize,
    pub street: bool,
    pub keys: [u32; MAX_VISIBLE],
}
struct Frame {
    packed: Vec<Packed>,
    scratch: Vec<Tagged>,
    printed: [bool; MAX_VISIBLE],
    eye: [f32; 3],
    wear: f32,
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            packed: Vec::with_capacity(MAX_VISIBLE),
            scratch: Vec::with_capacity(MAX_VISIBLE),
            printed: [false; MAX_VISIBLE],
            eye: [0.; 3],
            wear: 1.,
            status: Status::default(),
        }
    }
    fn prepare(
        &mut self,
        keys: &[Key],
        camera: Camera,
        street: bool,
        wear: f32,
        instances: &[Instance],
    ) -> Result<(Status, [bool; MAX_VISIBLE], [f32; 3])> {
        ensure!(
            instances.len() <= MAX_VISIBLE && wear.is_finite() && (0.0..=1.).contains(&wear),
            "stop-sign instance/wear bounds"
        );
        ensure!(
            camera
                .eye
                .into_iter()
                .chain(camera.target)
                .all(f64::is_finite),
            "invalid stop-sign camera"
        );
        let eye = glam::DVec3::from_array(camera.eye);
        let forward = (glam::DVec3::from_array(camera.target) - eye)
            .try_normalize()
            .context("zero stop-sign camera direction")?;
        for (i, s) in instances.iter().enumerate() {
            ensure!(
                instances[..i].iter().all(|old| old.key != s.key)
                    && keys.iter().any(|k| k.key == s.key),
                "unknown/duplicate actual stop-sign key"
            );
            ensure!(
                s.angle.is_finite() && s.root.iter().flatten().all(|v| v.is_finite()),
                "nonfinite source stop-sign pose"
            );
            let mut expected = glam::Mat4::IDENTITY.to_cols_array_2d();
            expected[3] = s.root[3];
            ensure!(
                s.root == expected
                    && s.root[3][3] == 1.
                    && s.root[3][..3].iter().all(|v| v.abs() <= 600000.),
                "standing stop-sign root must be actual unrotated T(x,height,-y)"
            );
        }
        let mut printed = [false; MAX_VISIBLE];
        let mut status = Status {
            visible: instances.len(),
            street,
            ..Default::default()
        };
        self.scratch.clear();
        for (i, s) in instances.iter().enumerate() {
            let index = keys.iter().position(|k| k.key == s.key).unwrap();
            let key = keys[index];
            let p = glam::DVec3::new(
                f64::from(s.root[3][0]),
                f64::from(s.root[3][1]),
                f64::from(s.root[3][2]),
            );
            let radius = if self.printed[index] { 55. } else { 45. };
            let near = street && (p.x - eye.x).powi(2) + (p.z - eye.z).powi(2) < radius * radius;
            printed[index] = near;
            status.printed += usize::from(near);
            status.keys[i] = s.key;
            self.scratch.push(Tagged {
                pose: Packed {
                    model: s.root,
                    rotation: [s.angle.cos() as f32, s.angle.sin() as f32],
                    printed: if near { key.printed } else { 0 },
                    label: key.label,
                },
                depth: (p - eye).dot(forward),
                order: i,
            });
        }
        // Source transparent symbol sorting, stable for equal-depth inputs.
        self.scratch
            .sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth).then(a.order.cmp(&b.order)));
        self.packed.clear();
        self.packed.extend(self.scratch.iter().map(|p| p.pose));
        Ok((status, printed, camera.eye.map(|v| v as f32)))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.packed.capacity() * 80
            + self.scratch.capacity() * size_of::<Tagged>()
    }
}
#[derive(Clone, Copy, Debug)]
pub struct PreparationPlan {
    pub retained_buffers: u64,
    pub retained_textures: u64,
    pub uploaded_base_bytes: u64,
    pub mip_passes: u32,
    pub temporary_uniform_bytes: u64,
}
pub fn plan(source: &PreparedStopSigns, limits: &wgpu::Limits) -> Result<PreparationPlan> {
    ensure!(
        limits.max_bind_groups >= 4
            && limits.max_bindings_per_bind_group >= 5
            && limits.max_vertex_buffers >= 1
            && limits.max_vertex_attributes >= 5
            && limits.max_vertex_buffer_array_stride >= 48
            && limits.max_storage_buffers_per_shader_stage >= 1
            && limits.max_storage_buffer_binding_size >= (MAX_VISIBLE * 80) as u64
            && limits.max_buffer_size >= source.vertices().len() as u64 * 48
            && limits.max_sampled_textures_per_shader_stage >= 7
            && limits.max_samplers_per_shader_stage >= 3
            // Camera + material + shared light + source atmosphere.
            && limits.max_uniform_buffers_per_shader_stage >= 4
            && limits.max_inter_stage_shader_variables >= 7
            && limits.max_texture_dimension_2d >= 1024
            && limits.max_texture_array_layers > source.signs().len() as u32,
        "stop-sign material/array/pose limits unsupported"
    );
    let buffers =
        (source.vertices().len() * 48 + source.indices().len() * 4 + MAX_VISIBLE * 80 + 32) as u64;
    let textures = source.gpu_texture_bytes();
    ensure!(
        buffers + textures <= 32 * 1024 * 1024,
        "stop-sign retained GPU byte bound"
    );
    Ok(PreparationPlan {
        retained_buffers: buffers,
        retained_textures: textures,
        uploaded_base_bytes: source.textures().iter().map(|t| t.rgba.len() as u64).sum(),
        mip_passes: source.textures().iter().map(|t| t.mip_levels() - 1).sum(),
        temporary_uniform_bytes: 4,
    })
}
struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
pub struct ReadyStopSigns {
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    source: PreparedStopSigns,
    keys: Vec<Key>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    material: wgpu::Buffer,
    _pose_layout: wgpu::BindGroupLayout,
    _material_layout: wgpu::BindGroupLayout,
    pose_bind: wgpu::BindGroup,
    material_bind: wgpu::BindGroup,
    textures: mips::Textures,
    _sampler: wgpu::Sampler,
    legacy: [wgpu::RenderPipeline; 5],
    pipelines: Option<[wgpu::RenderPipeline; 5]>,
    frame: Frame,
    plan: PreparationPlan,
}
impl ReadyStopSigns {
    pub fn owns(&self, s: &PreparedStopSigns) -> bool {
        s.owns(&self.owner)
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "stop-sign renderer/generation mismatch"
        );
        match (&self.scene, &r.source_scene) {
            (Some(a), Some(b)) => {
                r.check_source_owner(b)?;
                ensure!(
                    Arc::ptr_eq(&a.token, b.city_token())
                        && a.profile == b.profile()
                        && a.samples == b.sample_count(),
                    "stop-sign scene/profile owner mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("stop-sign scene replaced; cold preparation required"),
        };
        Ok(())
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>()
            + self.frame.cpu_bytes()
            + self.keys.capacity() * size_of::<Key>()
            + self.textures.layers.capacity() * 4
    }
    fn bind<'a>(&'a self, p: &mut wgpu::RenderPass<'a>) {
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        transparent: bool,
    ) {
        if self.frame.status.visible == 0 || transparent && self.frame.status.street {
            return;
        }
        let pipelines = if source {
            self.pipelines.as_ref().unwrap()
        } else {
            &self.legacy
        };
        self.bind(p);
        let parts: &[usize] = if transparent {
            &[3]
        } else if self.frame.status.street {
            &[0, 1]
        } else {
            &[2, 4]
        };
        for &role in parts {
            let range = self.source.ranges()[role].clone();
            p.set_pipeline(&pipelines[role]);
            p.draw_indexed(range.clone(), 0, 0..self.frame.status.visible as u32);
            stats.actor_draws += 1;
            stats.stop_sign_draws += 1;
            stats.stop_sign_transparent_draws += u64::from(transparent);
            stats.triangles +=
                u64::from(range.end - range.start) * self.frame.status.visible as u64 / 3;
        }
        if !transparent {
            stats.stop_sign_instances += self.frame.status.visible as u64;
            stats.stop_sign_printed_instances += self.frame.status.printed as u64;
        }
    }
}
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    role: usize,
    source: bool,
    samples: u32,
) -> wgpu::RenderPipeline {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2,4=>Uint32];
    r.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("source StopSign family"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_stop"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(["fs_frame", "fs_print", "fs_pole", "fs_icon", "fs_name"][role]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if source { SCENE_FORMAT } else { r.format },
                    blend: if role == 3 {
                        Some(wgpu::BlendState::ALPHA_BLENDING)
                    } else {
                        None
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: if role >= 3 {
                    None
                } else {
                    Some(wgpu::Face::Back)
                },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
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
}
impl Renderer {
    pub async fn prepare_stop_signs(&self, s: &PreparedStopSigns) -> Result<ReadyStopSigns> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let plan = plan(s, &self.device.limits())?;
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(mips::FORMAT),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let scene = self.source_scene.as_ref().map(|s| Scene {
            token: s.city_token().clone(),
            profile: s.profile(),
            samples: s.sample_count(),
        });
        if let Some(s) = &self.source_scene {
            self.check_source_owner(s)?;
        }
        let shared = if let Some(s) = &scene {
            let light = self
                .shared_lighting
                .as_ref()
                .context("stop-sign lighting missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("stop-sign atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        let legacy_code = shader(None)?;
        let source_code = scene
            .as_ref()
            .map(|s| shader(Some(s.profile)))
            .transpose()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cold StopSign mip/resource preparation"),
            });
        let textures = mips::prepare(self, s, &mut encoder)?;
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("original StopSign vertices"),
                contents: bytemuck::cast_slice(s.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("original StopSign indices"),
                contents: bytemuck::cast_slice(s.indices()),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained stop-sign poses"),
            size: (MAX_VISIBLE * 80) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let material = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("source stop frame rough/metal/wear"),
                contents: bytemuck::cast_slice(&[0.76f32, 0.12, 1., 0., 0., 0., 0., 0.]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("retained StopSign pose array"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new((MAX_VISIBLE * 80) as u64),
                    },
                    count: None,
                }],
            });
        let texture_entry = |binding, dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("source StopSign Canvas arrays/material"),
                    entries: &[
                        texture_entry(0, wgpu::TextureViewDimension::D2Array),
                        texture_entry(1, wgpu::TextureViewDimension::D2Array),
                        texture_entry(2, wgpu::TextureViewDimension::D2),
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 4,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: std::num::NonZeroU64::new(32),
                            },
                            count: None,
                        },
                    ],
                });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("source Canvas clamp linear mip anisotropy4"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let pose_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained source stop poses"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let material_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained StopSign source bitmaps/material"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&textures.views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&textures.views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&textures.views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: material.as_entire_binding(),
                },
            ],
        });
        let make = |code: String, shared: Option<&wgpu::BindGroupLayout>, samples| {
            let mut groups = vec![
                Some(&self.camera_layout),
                Some(&pose_layout),
                Some(&material_layout),
            ];
            if let Some(shared) = shared {
                groups.push(Some(shared));
            }
            let layout = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("coherent stop-sign layouts"),
                    bind_group_layouts: &groups,
                    immediate_size: 0,
                });
            let module = self
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("actual StopSign material families"),
                    source: wgpu::ShaderSource::Wgsl(code.into()),
                });
            std::array::from_fn(|role| {
                pipeline(self, &module, &layout, role, shared.is_some(), samples)
            })
        };
        let legacy = make(legacy_code, None, 1);
        let pipelines = source_code.map(|code| make(code, shared, scene.as_ref().unwrap().samples));
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let submission = self.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete StopSign GPU preparation: {e}");
        }
        let keys = s
            .signs()
            .iter()
            .map(|s| Key {
                key: s.key,
                printed: textures.layers[s.print_texture],
                label: textures.layers[s.label_texture],
            })
            .collect();
        let ready = ReadyStopSigns {
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            source: s.clone(),
            keys,
            vertices,
            indices,
            poses,
            material,
            _pose_layout: pose_layout,
            _material_layout: material_layout,
            pose_bind,
            material_bind,
            textures,
            _sampler: sampler,
            legacy,
            pipelines,
            frame: Frame::new(),
            plan,
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_stop_signs(
        &mut self,
        ready: ReadyStopSigns,
        s: &PreparedStopSigns,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "stop-sign prepared asset owner mismatch");
        self.stop_signs = Some(ready);
        Ok(())
    }
    pub fn update_stop_signs(
        &mut self,
        s: &PreparedStopSigns,
        camera: Camera,
        street: bool,
        wear: f32,
        instances: &[Instance],
    ) -> Result<()> {
        let bank = self
            .stop_signs
            .as_ref()
            .context("stop signs not prepared")?;
        bank.check(self)?;
        ensure!(bank.owns(s), "stop-sign frame model/catalog owner mismatch");
        let bank = self.stop_signs.as_mut().unwrap();
        let (status, printed, eye) = bank
            .frame
            .prepare(&bank.keys, camera, street, wear, instances)?;
        if !bank.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&bank.frame.packed);
            self.queue.write_buffer(&bank.poses, 0, bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += 1;
            }
        }
        if bank.frame.wear != wear {
            self.queue.write_buffer(
                &bank.material,
                0,
                bytemuck::cast_slice(&[0.76f32, 0.12, wear, 0., 0., 0., 0., 0.]),
            );
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += 32;
                u.1 += 1;
            }
        }
        bank.frame.status = status;
        bank.frame.printed = printed;
        bank.frame.eye = eye;
        bank.frame.wear = wear;
        Ok(())
    }
    pub fn stop_signs_ready(&self) -> bool {
        self.stop_signs
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    pub fn stop_sign_status(&self) -> Option<Status> {
        self.stop_signs.as_ref().map(|b| b.frame.status)
    }
    pub fn retained_stop_sign_buffer_bytes(&self) -> u64 {
        self.stop_signs
            .as_ref()
            .map_or(0, |b| b.plan.retained_buffers)
    }
    pub fn retained_stop_sign_texture_bytes(&self) -> u64 {
        self.stop_signs.as_ref().map_or(0, |b| b.textures.bytes)
    }
    /// Staging/handles only; immutable CPU pixels/geometry share source owner.
    pub fn retained_stop_sign_cpu_bytes(&self) -> usize {
        self.stop_signs
            .as_ref()
            .map_or(0, ReadyStopSigns::retained_cpu_bytes)
    }
    pub(crate) fn check_stop_signs_source(&self, camera: &crate::CameraUniform) -> Result<()> {
        if let Some(b) = &self.stop_signs
            && b.frame.status.visible > 0
        {
            b.check(self)?;
            ensure!(
                b.pipelines.is_some() && b.frame.eye == camera.eye[..3],
                "stop-sign source camera/profile mismatch"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn camera() -> Camera {
        Camera {
            eye: [0., 1.75, 0.],
            target: [10., 1.75, 0.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        }
    }
    fn key() -> [Key; 1] {
        [Key {
            key: 70,
            printed: 1,
            label: 0,
        }]
    }
    fn instance(key: u32, x: f32) -> Instance {
        Instance {
            key,
            root: glam::Mat4::from_translation(glam::vec3(x, 15.259, 0.)).to_cols_array_2d(),
            angle: 1.468526094444659,
        }
    }
    #[test]
    fn source_print_hysteresis_resets_on_overhead_and_omission_without_resource_work() {
        let mut f = Frame::new();
        for (street, x, want) in [
            (true, 45., false),
            (true, 44., true),
            (true, 54., true),
            (true, 55., false),
            (true, 54., false),
            (true, 44., true),
            (false, 44., false),
            (true, 54., false),
        ] {
            let (s, p, eye) = f
                .prepare(&key(), camera(), street, 1., &[instance(70, x)])
                .unwrap();
            f.status = s;
            f.printed = p;
            f.eye = eye;
            assert_eq!(s.printed, usize::from(want));
            assert_eq!(f.packed[0].printed, u32::from(want));
            assert_eq!(
                f.packed[0].rotation,
                [
                    1.468526094444659f64.cos() as f32,
                    1.468526094444659f64.sin() as f32
                ]
            );
        }
        let (s, p, _) = f.prepare(&key(), camera(), true, 1., &[]).unwrap();
        assert_eq!(s.visible, 0);
        assert!(!p[0]);
    }
    #[test]
    fn bounded_packets_sort_transparent_symbols_and_preserve_last_data_on_rejection() {
        let keys: Vec<_> = (0..MAX_VISIBLE)
            .map(|i| Key {
                key: i as u32,
                printed: i as u32 + 1,
                label: i as u32,
            })
            .collect();
        let mut input: Vec<_> = (0..MAX_VISIBLE)
            .map(|i| instance(i as u32, i as f32 + 1.))
            .collect();
        let mut f = Frame::new();
        let bytes = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            let (s, p, eye) = f.prepare(&keys, camera(), false, 1., &input).unwrap();
            f.status = s;
            f.printed = p;
            f.eye = eye;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), bytes);
        assert_eq!(f.packed[0].model[3][0], 8.);
        let old = bytemuck::cast_slice::<_, u8>(&f.packed).to_vec();
        for edit in 0..4 {
            let mut bad = input[0];
            match edit {
                0 => bad.key = 999,
                1 => bad.root[0][0] = 1.35,
                2 => bad.angle = f64::NAN,
                _ => bad.root[3][0] = f32::INFINITY,
            };
            assert!(f.prepare(&keys, camera(), true, 1., &[bad]).is_err());
        }
        assert!(
            f.prepare(&keys, camera(), true, 1., &[input[0], input[0]])
                .is_err()
        );
        assert!(f.prepare(&keys, camera(), true, -1., &input).is_err());
        assert_eq!(bytemuck::cast_slice::<_, u8>(&f.packed), old);
    }
    #[test]
    fn complete_family_shaders_storage_and_literal_mip_pass_validate_without_device() {
        for p in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = shader(p).unwrap();
            let m = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
            for entry in [
                "vs_stop", "fs_frame", "fs_print", "fs_pole", "fs_icon", "fs_name",
            ] {
                assert!(m.entry_points.iter().any(|e| e.name == entry));
            }
            let pose = m
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("Pose"))
                .unwrap()
                .1;
            let wgpu::naga::TypeInner::Struct { members, span } = &pose.inner else {
                panic!("pose layout")
            };
            assert_eq!(*span, 80);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 64, 72, 76]
            );
        }
        assert_eq!(size_of::<Packed>(), 80);
        assert_eq!(std::mem::offset_of!(Packed, printed), 72);
        let m = wgpu::naga::front::wgsl::parse_str(crate::building_plaster_mips::WGSL).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        fn compile_send(r: &Renderer, s: &PreparedStopSigns) {
            fn send(_: impl Send) {}
            send(r.prepare_stop_signs(s));
        }
        let _ = compile_send;
    }
}
