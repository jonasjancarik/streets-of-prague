//! Retained genuine standing Source signal heads. Placement, phase/time production,
//! collisions and post lifecycle are caller-owned; no I/O or gameplay state here.
crate::antialiasing::visit::fields!(ReadySignalHeads; pipelines,cues; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::signal_heads::{Identity, PreparedSignalHeads};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
mod frame;
mod mips;
mod shader;
#[cfg(test)]
mod tests;
pub use frame::{Frame, Instance, Status};
pub use shader::shader;
pub const MAX_HEADS: usize = 800;
pub const OWNED_GPU_BYTES: u64 = 403328;
/// Extra raw handles plus three simultaneously assembled source copies. AA
/// wrapper/Arc recipes are separately prepaid by the existing static-slot census.
pub const CUE_CPU_BYTES:usize=2*size_of::<wgpu::RenderPipeline>()+3*include_str!("signal_heads/cues.wgsl").len();
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Materials {
    base: [[f32; 4]; 2],
    on: [[f32; 4]; 3],
    off: [[f32; 4]; 3],
    wear: [[f32; 4]; 2],
    mottle: [f32; 4],
}
const _: () = assert!(size_of::<Materials>() == 176);
impl Materials {
    fn new(s: &PreparedSignalHeads) -> Result<Self> {
        let p = s.provenance();
        ensure!(p.materials.len() == 6, "source signal material count");
        let mut out: Self = bytemuck::Zeroable::zeroed();
        for (i, m) in p.materials[..2].iter().enumerate() {
            let w = m.wear.as_ref().context("missing actual signal wear")?;
            ensure!(
                w.world && !w.glass && !w.height_attr,
                "unsupported signal wear coordinate contract"
            );
            out.base[i] = [m.color[0], m.color[1], m.color[2], m.opacity];
            out.wear[i] = [w.foot, w.grime, w.streaks, w.dust];
            out.mottle[i] = w.mottle;
        }
        for i in 0..3 {
            out.on[i] = [
                p.palette_on[i][0],
                p.palette_on[i][1],
                p.palette_on[i][2],
                1.,
            ];
            out.off[i] = [
                p.palette_off[i][0],
                p.palette_off[i][1],
                p.palette_off[i][2],
                1.,
            ];
        }
        Ok(out)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct PreparationPlan {
    pub retained_buffers: u64,
    pub retained_textures: u64,
    pub base_upload_bytes: u64,
    pub mip_passes: u32,
    pub temporary_uniform_bytes: u64,
}
pub fn plan(s: &PreparedSignalHeads, l: &wgpu::Limits) -> Result<PreparationPlan> {
    let geometry = (size_of_val(s.vertices()) + size_of_val(s.indices())) as u64;
    ensure!(
        s.vertices().len() == 1371 && s.indices().len() == 5064,
        "canonical signal geometry bounds"
    );
    ensure!(
        l.max_bind_groups >= 4
            && l.max_bind_groups_plus_vertex_buffers >= 5
            && l.max_bindings_per_bind_group >= 8
            && l.max_vertex_buffers >= 1
            && l.max_vertex_attributes >= 3
            && l.max_vertex_buffer_array_stride >= 32
            && l.max_storage_buffers_per_shader_stage >= 1
            && l.max_storage_buffer_binding_size >= 76800
            && l.max_buffer_size >= 76800
            && l.max_uniform_buffers_per_shader_stage >= 5
            && l.max_buffers_and_acceleration_structures_per_shader_stage >= 5
            && l.max_uniform_buffer_binding_size >= 304
            && l.max_sampled_textures_per_shader_stage >= 6
            && l.max_samplers_per_shader_stage >= 3
            && l.max_inter_stage_shader_variables >= 6
            && l.max_texture_dimension_2d >= 256,
        "signal family resources unsupported"
    );
    let buffers = geometry
        + (MAX_HEADS * size_of::<frame::Packed>()) as u64
        + size_of::<frame::Uniform>() as u64
        + size_of::<Materials>() as u64;
    ensure!(
        buffers + mips::GPU_BYTES == OWNED_GPU_BYTES,
        "source signal GPU accounting changed"
    );
    Ok(PreparationPlan {
        retained_buffers: buffers,
        retained_textures: mips::GPU_BYTES,
        base_upload_bytes: 196608,
        mip_passes: 15,
        temporary_uniform_bytes: crate::building_plaster_mips::NO_FLIP_BYTES,
    })
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct DrawCounts {
    pub draws: u64,
    pub heads: u64,
    pub lamps: u64,
    pub triangles: u64,
}
pub struct ReadySignalHeads {
    owner: Identity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    light: Arc<()>,
    profile: SourceProfile,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    uniform: wgpu::Buffer,
    _material: wgpu::Buffer,
    _pose_layout: wgpu::BindGroupLayout,
    _material_layout: wgpu::BindGroupLayout,
    pose_bind: wgpu::BindGroup,
    material_bind: wgpu::BindGroup,
    _textures: mips::Textures,
    _sampler: wgpu::Sampler,
    pipelines: [[crate::antialiasing::Pipeline; 5]; 2],
    cues: [crate::antialiasing::Pipeline; 2],
    ranges: [std::ops::Range<u32>; 9],
    staging: frame::Staging,
    plan: PreparationPlan,
}
impl ReadySignalHeads {
    pub fn owns(&self, s: &PreparedSignalHeads) -> bool {
        s.owns(&self.owner)
    }
    pub fn profile(&self) -> SourceProfile {
        self.profile
    }
    pub fn sample_count(&self) -> u32 {
        self.samples
    }
    pub fn status(&self) -> Status {
        self.staging.status
    }
    pub fn retained_gpu_bytes(&self) -> u64 {
        self.plan.retained_buffers + self.plan.retained_textures
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.plan.retained_buffers
    }
    pub fn texture_bytes(&self) -> u64 {
        self.plan.retained_textures
    }
    /// Bank staging only; the caller's immutable CPU asset is separately owned.
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<frame::Staging>() + self.staging.cpu_bytes()
    }
    pub fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "signal renderer/generation owner mismatch"
        );
        let s = r
            .source_scene
            .as_ref()
            .context("signal source scene missing")?;
        r.check_source_owner(s)?;
        let l = r
            .shared_lighting
            .as_ref()
            .context("signal shared lighting missing")?;
        ensure!(
            Arc::ptr_eq(&self.scene, s.city_token())
                && self.profile == s.profile()
                && self.samples == s.sample_count()
                && Arc::ptr_eq(&self.light, l.atmosphere_resources().3),
            "signal source scene/lighting replaced"
        );
        Ok(())
    }
    pub fn check_camera(&self, c: &crate::CameraUniform) -> Result<()> {
        ensure!(
            self.staging.status.heads == 0
                || bytemuck::bytes_of(&self.staging.camera) == bytemuck::bytes_of(c),
            "signal actual camera VP/eye/aspect mismatch"
        );
        Ok(())
    }
    pub fn clear(&mut self) {
        self.staging.status = Status::default();
        self.staging.poses.clear();
    }
    pub fn update(
        &mut self,
        r: &Renderer,
        f: &Frame,
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<Status> {
        self.check(r)?;
        let previous = self.staging.uniform;
        let changed = self.staging.prepare(f, instances)?;
        if !self.staging.poses.is_empty() {
            if !changed.is_empty() {
                let offset = (changed.start * size_of::<frame::Packed>()) as u64;
                let bytes = bytemuck::cast_slice(&self.staging.poses[changed]);
                r.queue.write_buffer(&self.poses, offset, bytes);
                self.staging.status.upload_bytes = bytes.len() as u64;
                self.staging.status.upload_writes += 1;
            }
            if bytemuck::bytes_of(&previous) != bytemuck::bytes_of(&self.staging.uniform) {
                r.queue
                    .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.staging.uniform));
                self.staging.status.upload_bytes += 80;
                self.staging.status.upload_writes += 1;
            }
        }
        Ok(self.status())
    }
    /// Source overview-only transparent renderOrder5, after opaque/ordinary glazing.
    /// No extra poses, geometry, textures or uploads: the accepted packet is read directly.
    pub(crate) fn draw_cues<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawCounts){self.draw_cues_from(p,stats,&self.pose_bind,None);}
    pub(crate) fn draw_cues_from<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawCounts,bind:&wgpu::BindGroup,probe:Option<[&'a wgpu::RenderPipeline;2]>){
        let counts=self.status().cue_counts();
        if counts==[0,0]{return;}
        p.set_bind_group(1,bind,&[]);p.set_bind_group(2,&self.material_bind,&[]);
        for (role,count) in counts.into_iter().enumerate(){if count==0{continue;}let pipeline:&wgpu::RenderPipeline=probe.map_or(&self.cues[role],|p|p[role]);p.set_pipeline(pipeline);p.draw(0..6,0..count as u32);stats.draws+=1;stats.triangles+=2*count as u64;}
    }
    /// Parent has bound the matching camera and shared group3 in the opaque HDR pass.
    pub fn draw<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawCounts) {
        self.draw_from(p, stats, &self.pose_bind);
    }
    /// Source wet-street mirror (mirror.ts: signals.ts poles/boxes/lamps are
    /// `mirrored`): the same staged poses, read through a mirror-owned View.
    pub(crate) fn mirror_bind(&self, device: &wgpu::Device, view: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source mirror signal reflected view + staged poses"),
            layout: &self._pose_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.poses.as_entire_binding() },
            ],
        })
    }
    /// The poses buffer the mirror's bind group must reference (bank identity).
    pub(crate) fn mirror_key(&self) -> &wgpu::Buffer {
        &self.poses
    }
    /// The eye the poses are relative to, and the staged View controls.
    pub(crate) fn mirror_staged(&self) -> ([f32; 4], [u32; 4]) {
        let controls: [u32; 4] = bytemuck::pod_read_unaligned(&bytemuck::bytes_of(&self.staging.uniform)[64..80]);
        (self.staging.camera.eye, controls)
    }
    /// As `draw`, with group 1 = `pose_bind` (the scene's or the mirror's View).
    pub(crate) fn draw_from<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawCounts,pose_bind:&wgpu::BindGroup){self.draw_from_with(p,stats,pose_bind,None);}
    pub(crate) fn draw_from_with<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawCounts, pose_bind: &wgpu::BindGroup,probe:Option<[[&'a wgpu::RenderPipeline;5];2]>) {
        let s = self.status();
        if s.heads == 0 {
            return;
        }
        let street = usize::from(s.street);
        let parts = if s.street {
            [0, 5, 7, 6, 8]
        } else {
            [0, 1, 3, 2, 4]
        };
        let counts = [s.heads, s.cars, s.walks, s.cars * 3, s.walks * 2];
        p.set_bind_group(1, pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for role in 0..5 {
            if counts[role] == 0 {
                continue;
            }
            let range = self.ranges[parts[role]].clone();
            let pipeline:&wgpu::RenderPipeline=probe.map_or(&self.pipelines[street][role],|p|p[street][role]);
            p.set_pipeline(pipeline);
            p.draw_indexed(range.clone(), 0, 0..counts[role] as u32);
            stats.draws += 1;
            stats.triangles += u64::from(range.end - range.start) * counts[role] as u64 / 3;
        }
        stats.heads += s.heads as u64;
        stats.lamps += (s.cars * 3 + s.walks * 2) as u64;
    }
}
fn buffer_entry(
    binding: u32,
    uniform: bool,
    bytes: u64,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: if uniform {
                wgpu::BufferBindingType::Uniform
            } else {
                wgpu::BufferBindingType::Storage { read_only: true }
            },
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(bytes),
        },
        count: None,
    }
}
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    street: bool,
    role: usize,
    samples: u32,
) -> crate::antialiasing::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
    crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("source signal family"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(
                    [
                        "vs_pole",
                        "vs_car_head",
                        "vs_ped_head",
                        "vs_car_lens",
                        "vs_ped_lens",
                    ][role],
                ),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(match role {
                    0 => "fs_pole",
                    1 | 2 => "fs_head",
                    3 if street => "fs_car_lens",
                    4 if street => "fs_ped_lens",
                    _ => "fs_lens",
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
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
    pub async fn prepare_signal_heads(&self, s: &PreparedSignalHeads) -> Result<ReadySignalHeads> {
        ensure!(
            !cfg!(target_arch = "wasm32"),
            "native signal bank awaits independent browser preparation qualification"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let plan = plan(s, &self.device.limits())?;
        let materials = Materials::new(s)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("signal bank requires installed source scene")?;
        self.check_source_owner(scene)?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("signal lighting missing")?;
        let shared = if scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost {
            &self
                .shared_atmosphere
                .as_ref()
                .context("signal atmosphere missing")?
                .layout
        } else {
            light.layout()
        };
        crate::building_plaster_mips::validate_limits(&self.device.limits())?;
        // Both actual source atlases are POT and anisotropy1; do not require
        // unrelated plaster NPOT/anisotropy capabilities for this family.
        let optics = self.adapter.get_texture_format_features(mips::FORMAT);
        ensure!(
            optics
                .allowed_usages
                .contains(crate::building_plaster_mips::USAGES)
                && optics
                    .flags
                    .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
            "source signal raw optics need filtered render/copy RGBA8Unorm"
        );
        let color = self.adapter.get_texture_format_features(SCENE_FORMAT);
        ensure!(color.flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE),"Source signal cues need actual HDR additive blending");
        let depth = self
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::Depth32Float);
        crate::source_scene::validate_multisample_formats(color, depth, scene.sample_count())?;
        let code = shader(scene.profile())?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cold source signal bank"),
            });
        let textures = mips::prepare(self, s, &mut encoder);
        let init = |label, contents, usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
        };
        let vertices = init(
            "actual signal vertex bank",
            bytemuck::cast_slice(s.vertices()),
            wgpu::BufferUsages::VERTEX,
        );
        let indices = init(
            "actual signal index bank",
            bytemuck::cast_slice(s.indices()),
            wgpu::BufferUsages::INDEX,
        );
        let material = init(
            "actual signal palette/wear",
            bytemuck::bytes_of(&materials),
            wgpu::BufferUsages::UNIFORM,
        );
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained signal poses800"),
            size: 76800,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained signal relative view"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("signal poses/frame layout"),
                entries: &[
                    buffer_entry(0, true, 80, wgpu::ShaderStages::VERTEX_FRAGMENT),
                    buffer_entry(1, false, 76800, wgpu::ShaderStages::VERTEX),
                ],
            });
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("signal raw optics/material layout"),
                    entries: &[
                        buffer_entry(0, true, 176, wgpu::ShaderStages::VERTEX_FRAGMENT),
                        texture_entry(1),
                        texture_entry(2),
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("source signal clamp linear mip"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let pose_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained signal poses/frame"),
            layout: &pose_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: poses.as_entire_binding(),
                },
            ],
        });
        let material_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained signal optics/material"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: material.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&textures.views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&textures.views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("signal coherent source layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&pose_layout),
                    Some(&material_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("actual standing signal materials"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        // Keep the probe's two groups of five followed by both cues, but
        // schedule individual materials so a slow role cannot pin a group.
        use crate::antialiasing::street_variants;
        let ([a, b, c, d, e, f, g, h, i, j, k, l], workers) =
            street_variants::prepare(self, |slot| {
                if slot < 10 {
                    pipeline(self, &module, &layout, slot >= 5, slot % 5, scene.sample_count())
                } else {
                    cue_pipeline(self, &module, &layout, slot - 10, scene.sample_count())
                }
            }, street_variants::pop);
        let pipelines = [[a, b, c, d, e], [f, g, h, i, j]];
        let cues = [k, l];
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
        for errors in workers { errors.await?; }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete signal bank preparation: {e}");
        }
        let ready = ReadySignalHeads {
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            light: light.atmosphere_resources().3.clone(),
            profile: scene.profile(),
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            uniform,
            _material: material,
            _pose_layout: pose_layout,
            _material_layout: material_layout,
            pose_bind,
            material_bind,
            _textures: textures,
            _sampler: sampler,
            pipelines,
            cues,
            ranges: std::array::from_fn(|i| {
                s.mesh(sop_world::models::signal_heads::PARTS[i]).indices()
            }),
            staging: frame::Staging::new(),
            plan,
        };
        ready.check(self)?;
        Ok(ready)
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadySignalHeads{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;12]{std::array::from_fn(|i|if i<10{&self.pipelines[i/5][i%5]}else{&self.cues[i-10]})}}

impl Status {
    /// Genuine primary Source visibility, also retained in wet/probe captures.
    pub(crate) fn cue_counts(&self)->[usize;2]{if self.street{[0,0]}else{[self.walks,self.cars]}}
}
const CUE_BLEND:wgpu::BlendState=wgpu::BlendState{color:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::SrcAlpha,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add},alpha:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::Zero,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add}};
fn cue_pipeline(r:&Renderer,module:&wgpu::ShaderModule,layout:&wgpu::PipelineLayout,role:usize,samples:u32)->crate::antialiasing::Pipeline{
    // mirror.ts mirroredGlow adds RGB while leaving destination coverage alpha intact.
    let blend=CUE_BLEND;
    crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor{
        label:Some("Source overview signal glow/flare"),layout:Some(layout),
        vertex:wgpu::VertexState{module,entry_point:Some(["vs_signal_glow","vs_signal_flare"][role]),compilation_options:Default::default(),buffers:&[]},
        fragment:Some(wgpu::FragmentState{module,entry_point:Some(["fs_signal_glow","fs_signal_flare"][role]),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:SCENE_FORMAT,blend:Some(blend),write_mask:wgpu::ColorWrites::ALL})]}),
        primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),
        multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:None,
    })
}
