//! Retained Source metro pictures; no rides, post registration or knock.
//! The bank consumes actual native placement and cold decoded Canvas prints.
crate::antialiasing::visit::fields!(ReadyMetroMarkers; legacy, pipelines; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
mod filtering;
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_core::Camera;
use sop_world::models::{ModelIdentity, metro_markers::PreparedMetroMarkers};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
mod mips;
mod shader;
pub use shader::{shader,shader_for_storage};
pub const MAX_VISIBLE: usize = 128;
#[derive(Clone, Copy)]
pub struct Instance {
    pub key: u32,
    pub station: usize,
    pub root: [[f64; 4]; 4],
    pub angle: f64,
    pub detail: bool,
    pub shaft_fade: f32,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    world: [f32; 4],
    relative: [f32; 4],
    rotation: [f32; 2],
    printed: u32,
    icon: u32,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuData {
    projection: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    poses: [Packed; MAX_VISIBLE],
}
impl GpuData {
    fn upload(&self, n: usize) -> &[u8] {
        if n == 0 {
            &[]
        } else {
            &bytemuck::bytes_of(self)[..128 + 48 * n]
        }
    }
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
    pub detailed: usize,
    pub pending_detail: usize,
    pub fading: usize,
    pub street: bool,
    pub keys: [u32; 8],
}
struct Frame {
    data: GpuData,
    changed: bool,
    scratch: Vec<Tagged>,
    camera: crate::CameraUniform,
    wear: f32,
    dark: f32,
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            data: bytemuck::Zeroable::zeroed(),
            changed: false,
            scratch: Vec::with_capacity(MAX_VISIBLE),
            camera: bytemuck::Zeroable::zeroed(),
            wear: 1.,
            dark: 0.,
            status: Status::default(),
        }
    }
    #[allow(clippy::too_many_arguments)] // Actual Source camera/material inputs, no inferred state.
    fn prepare(
        &mut self,
        source: &PreparedMetroMarkers,
        loaded: &[Option<usize>; 8],
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        dark: f32,
        instances: &[Instance],
    ) -> Result<(Status, crate::CameraUniform)> {
        ensure!(
            instances.len() <= MAX_VISIBLE
                && wear.is_finite()
                && (0.0..=1.).contains(&wear)
                && dark.is_finite()
                && (0.0..=1.).contains(&dark),
            "metro-marker packet/material bounds"
        );
        ensure!(
            camera
                .eye
                .into_iter()
                .chain(camera.target)
                .chain(camera.up)
                .all(f64::is_finite)
                && aspect.is_finite()
                && aspect > 0.
                && camera.fov.is_finite()
                && camera.fov > 0.
                && camera.fov < 180.
                && camera.near.is_finite()
                && camera.near > 0.
                && camera.near < 4000.,
            "invalid metro-marker camera"
        );
        let eye = glam::DVec3::from_array(camera.eye);
        let forward = (glam::DVec3::from_array(camera.target) - eye)
            .try_normalize()
            .context("metro zero camera direction")?;
        let (p, mut v) = camera.matrices(aspect);
        let absolute = crate::CameraUniform::new(camera, aspect);
        v.w_axis = glam::DVec4::W;
        let projection = (p * v).as_mat4();
        ensure!(projection.is_finite(), "metro camera projection");
        // Validate whole packet before touching retained frame. No duplicate/unknown head keys.
        for (i, s) in instances.iter().enumerate() {
            ensure!(
                instances[..i].iter().all(|o| o.key != s.key)
                    && s.key < 4096
                    && s.angle.is_finite()
                    && (0.0..=1.0).contains(&s.shaft_fade)
                    && s.root.iter().flatten().all(|v| v.is_finite()),
                "metro invalid pose/key"
            );
            source.generic_for(s.station)?;
            let mut expected = glam::DMat4::IDENTITY.to_cols_array_2d();
            expected[3] = s.root[3];
            ensure!(
                s.root == expected
                    && s.root[3][3] == 1.
                    && s.root[3][..3].iter().all(|v| v.abs() <= 600000.),
                "metro root must be genuine T(x,height,-y)"
            );
        }
        let mut status = Status {
            visible: instances.len(),
            street,
            ..Default::default()
        };
        self.scratch.clear();
        for (i, s) in instances.iter().enumerate() {
            let root = glam::DVec3::from_array(s.root[3][..3].try_into().unwrap());
            let mut printed = source.generic_for(s.station)? as u32;
            if street && s.detail {
                if let Some(slot) = loaded.iter().position(|v| *v == Some(s.station)) {
                    printed = source.generic().len() as u32 + slot as u32;
                    status.detailed += 1;
                } else {
                    status.pending_detail += 1;
                }
            }
            if i < 8 {
                status.keys[i] = s.key;
            }
            let fade = s.shaft_fade;
            status.fading += usize::from(fade > 0.);
            self.scratch.push(Tagged {
                pose: Packed {
                    world: [root.x as f32, root.y as f32, root.z as f32, 1.],
                    relative: [
                        (root.x - eye.x) as f32,
                        (root.y - eye.y) as f32,
                        (root.z - eye.z) as f32,
                        fade,
                    ],
                    rotation: [s.angle.cos() as f32, s.angle.sin() as f32],
                    printed,
                    icon: source.icon_for(s.station)? as u32,
                },
                depth: (root - eye).dot(forward),
                order: i,
            });
        }
        self.scratch
            .sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth).then(a.order.cmp(&b.order)));
        let projection = projection.to_cols_array_2d();
        let view = v.as_mat4().to_cols_array_2d();
        self.changed = status.visible > self.status.visible
            || bytemuck::bytes_of(&self.data.projection) != bytemuck::bytes_of(&projection)
            || bytemuck::bytes_of(&self.data.view) != bytemuck::bytes_of(&view)
            || self.scratch.iter().zip(&self.data.poses)
                .any(|(new, old)| bytemuck::bytes_of(&new.pose) != bytemuck::bytes_of(old));
        if self.changed {
            self.data.projection = projection;
            self.data.view = view;
            for (i, p) in self.scratch.iter().enumerate() {
                self.data.poses[i] = p.pose;
            }
        }
        Ok((status, absolute))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.scratch.capacity() * size_of::<Tagged>()
    }
    fn check_camera(&self, camera: &crate::CameraUniform) -> Result<()> {
        ensure!(
            bytemuck::bytes_of(&self.camera) == bytemuck::bytes_of(camera),
            "metro camera VP/eye/aspect mismatch"
        );
        Ok(())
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
pub fn plan(source: &PreparedMetroMarkers, limits: &wgpu::Limits) -> Result<PreparationPlan> {
    plan_with_entries(source,limits,&crate::shared_atmosphere::layout_entries())
}
fn plan_with_entries(source:&PreparedMetroMarkers,limits:&wgpu::Limits,shared:&[wgpu::BindGroupLayoutEntry])->Result<PreparationPlan>{
    let storage=limits.max_storage_buffers_per_shader_stage!=0;
    let pose_fits=if storage{limits.max_storage_buffer_binding_size>=size_of::<GpuData>() as u64}else{limits.max_uniform_buffer_binding_size>=size_of::<GpuData>() as u64};
    // Validate the ACTUAL installed coherent layout, including shadow/lamp
    // buffers absent from this family's WGSL entry-point usage. WGPU counts
    // visible layout entries per stage, not only referenced shader globals.
    let mut uniforms=0;let mut textures=0;let mut samplers=0;
    for stage in [wgpu::ShaderStages::VERTEX,wgpu::ShaderStages::FRAGMENT]{
        let visible=|entry:&&wgpu::BindGroupLayoutEntry|entry.visibility.contains(stage);
        let u=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,..})).count() as u32
            +1+u32::from(stage==wgpu::ShaderStages::FRAGMENT)+u32::from(!storage&&stage==wgpu::ShaderStages::VERTEX);
        let t=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Texture{..})).count() as u32+if stage==wgpu::ShaderStages::FRAGMENT{3}else{0};
        let s=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Sampler(_))).count() as u32+if stage==wgpu::ShaderStages::FRAGMENT{2}else{0};
        uniforms=uniforms.max(u);textures=textures.max(t);samplers=samplers.max(s);
    }
    ensure!(
        limits.max_bind_groups >= 4
            && limits.max_bindings_per_bind_group >= shared.iter().map(|e|e.binding+1).max().unwrap_or(6).max(6)
            && limits.max_vertex_buffers >= 1
            && limits.max_vertex_attributes >= 5
            && limits.max_vertex_buffer_array_stride >= 48
            && pose_fits
            && limits.max_buffer_size >= source.vertices().len() as u64 * 48
            && limits.max_sampled_textures_per_shader_stage >= textures
            && limits.max_samplers_per_shader_stage >= samplers
            // Actual installed groups: camera + material + shared light +
            // Source atmosphere, plus the same draw-data block on GL2.
            && limits.max_uniform_buffers_per_shader_stage >= uniforms
            && limits.max_inter_stage_shader_variables >= 8
            && limits.max_texture_dimension_2d >= 1024
            && limits.max_texture_array_layers >= source.generic().len() as u32 + 8,
        "metro-marker material/array/pose limits unsupported"
    );
    let buffers =
        (source.vertices().len() * 48 + source.indices().len() * 4 + size_of::<GpuData>() + 36)
            as u64;
    let textures = mips::retained_bytes(source);
    ensure!(
        buffers + textures <= 48 * 1024 * 1024,
        "metro-marker retained GPU byte bound"
    );
    Ok(PreparationPlan {
        retained_buffers: buffers,
        retained_textures: textures,
        uploaded_base_bytes: source.generic().len() as u64 * 2 * 256 * 656 * 4 + source.icons().len() as u64 * 64 * 64 * 4,
        mip_passes: source.generic().len() as u32 * 2 * 9 + source.icons().len() as u32 * 6,
        temporary_uniform_bytes: crate::building_plaster_mips::NO_FLIP_BYTES,
    })
}
use crate::metro_prepare::{Preparation,Scene};
/// No Renderer/WebGame borrow survives this actual cold transaction.
pub struct MetroMarkersRequest { context:Preparation, source:PreparedMetroMarkers, plan:PreparationPlan }
#[derive(Clone,Copy,Debug)]
pub struct PreparationBytes {
    pub candidate_cpu:usize,
    pub resident_gpu:u64,
    pub initial_queue_gpu:u64,
    pub recurring_queue_gpu:u64,
}
pub fn preparation_bytes(source:&PreparedMetroMarkers,limits:&wgpu::Limits)->Result<PreparationBytes>{
    let plan=plan(source,limits)?;
    Ok(quoted_bytes(source,plan))
}
fn quoted_bytes(source:&PreparedMetroMarkers,plan:PreparationPlan)->PreparationBytes{
    PreparationBytes{
        candidate_cpu:size_of::<MetroMarkersRequest>()+size_of::<ReadyMetroMarkers>()+MAX_VISIBLE*size_of::<Tagged>(),
        resident_gpu:plan.retained_buffers+plan.retained_textures,
        initial_queue_gpu:plan.uploaded_base_bytes+source.vertices().len() as u64*48+source.indices().len() as u64*4+32,
        // An accepted picture can restore all eight retained station prints.
        // Each has two exact RGBA8 images; widths already have 256B row alignment.
        recurring_queue_gpu:(8*2*256*656*4+size_of::<GpuData>()+32) as u64,
    }
}
pub struct ReadyMetroMarkers {
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    source: PreparedMetroMarkers,
    loaded: [Option<usize>; 8],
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
    _icon_sampler: wgpu::Sampler,
    legacy: [crate::sun_shadows::Pipeline; 4],
    pipelines: Option<[crate::sun_shadows::Pipeline; 4]>,
    frame: Frame,
    plan: PreparationPlan,
    acknowledged:wgpu::Queue,
}
impl ReadyMetroMarkers {
    pub fn acknowledges(&self,queue:&wgpu::Queue)->bool{self.acknowledged==*queue}
    pub fn owns(&self, s: &PreparedMetroMarkers) -> bool {
        s.owns(&self.owner)
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "metro-marker renderer/generation mismatch"
        );
        match (&self.scene, &r.source_scene) {
            (Some(a), Some(b)) => {
                r.check_source_owner(b)?;
                ensure!(
                    Arc::ptr_eq(&a.token, b.city_token())
                        && a.profile == b.profile()
                        && a.samples == b.sample_count(),
                    "metro-marker scene/profile owner mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("metro-marker scene replaced; cold preparation required"),
        };
        Ok(())
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>() + self.frame.cpu_bytes()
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
            &[2]
        };
        for &role in parts {
            let range = self.source.ranges()[role].clone();
            p.set_pipeline(&pipelines[role]);
            p.draw_indexed(range.clone(), 0, 0..self.frame.status.visible as u32);
            stats.actor_draws += 1;
            stats.metro_marker_draws += 1;
            stats.metro_marker_transparent_draws += u64::from(transparent);
            stats.triangles +=
                u64::from(range.end - range.start) * self.frame.status.visible as u64 / 3;
        }
        if !transparent {
            stats.metro_marker_instances += self.frame.status.visible as u64;
            stats.metro_marker_detailed_instances += self.frame.status.detailed as u64;
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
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
            &[0]
        } else {
            &[2]
        };
        for &role in parts {
            let range = self.source.ranges()[role].clone();
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[role]));
            p.draw_indexed(range.clone(), 0, 0..self.frame.status.visible as u32);
            stats.actor_draws += 1;
            stats.metro_marker_draws += 1;
            stats.metro_marker_transparent_draws += u64::from(transparent);
            stats.triangles +=
                u64::from(range.end - range.start) * self.frame.status.visible as u64 / 3;
        }
        if !transparent {
            stats.metro_marker_instances += self.frame.status.visible as u64;
            stats.metro_marker_detailed_instances += self.frame.status.detailed as u64;
        }
    }
}
fn pipeline(
    device: &wgpu::Device,
    format:wgpu::TextureFormat,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    role: usize,
    source: bool,
    samples: u32,
) -> crate::sun_shadows::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2,4=>Uint32];
    crate::sun_shadows::Pipeline::new(device,&wgpu::RenderPipelineDescriptor {
            label: Some("source MetroMarker family"),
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
                entry_point: Some(["fs_frame", "fs_print", "fs_pole", "fs_icon"][role]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if source { SCENE_FORMAT } else { format },
                    blend: if role == 3 {
                        Some(wgpu::BlendState::ALPHA_BLENDING)
                    } else {
                        None
                    },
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
impl MetroMarkersRequest {
    pub async fn run(self)->Result<ReadyMetroMarkers>{
        let Self{context,source,plan}=self;let s=&source;
        context.loss.poll_and_check(&context.device,&context.lighting)?;
        let scene=context.scene.clone();let shared=context.shared.as_ref();
        let storage=context.device.limits().max_storage_buffers_per_shader_stage!=0;
        let legacy_code = shader_for_storage(None,storage)?;
        let source_code = scene
            .as_ref()
            .map(|s| shader_for_storage(Some(s.profile),storage))
            .transpose()?;
        let oom = context.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = context.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = context.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cold MetroMarker mip/resource preparation"),
            });
        let textures = mips::prepare(&context.device,&context.queue,s,&mut encoder)?;
        let vertices = context.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("original MetroMarker vertices"),
                contents: bytemuck::cast_slice(s.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = context.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("original MetroMarker indices"),
                contents: bytemuck::cast_slice(s.indices()),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = context.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained metro-marker poses"),
            size: size_of::<GpuData>() as u64,
            usage: if storage{wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST}else{wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST},
            mapped_at_creation: false,
        });
        let material = context.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("source metro steel rough/metal/wear"),
                contents: bytemuck::cast_slice(&[0.69f32, 0.16, 1., 0.025, 0., 0., 0., 0.]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let pose_layout = context.device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("retained MetroMarker pose array"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: if storage{wgpu::BufferBindingType::Storage { read_only: true }}else{wgpu::BufferBindingType::Uniform},
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(size_of::<GpuData>() as u64),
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
            context.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("source MetroMarker Canvas arrays/material"),
                    entries: &[
                        texture_entry(0, wgpu::TextureViewDimension::D2Array),
                        texture_entry(1, wgpu::TextureViewDimension::D2Array),
                        texture_entry(2, wgpu::TextureViewDimension::D2Array),
                        wgpu::BindGroupLayoutEntry {
                            binding: 5,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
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
        let sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("source Canvas clamp linear mip anisotropy4"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: context.filtering.authored(4),
            ..Default::default()
        });
        let icon_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source overview Canvas linear mip anisotropy1"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let pose_bind = context.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained source stop poses"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let material_bind = context.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained MetroMarker source bitmaps/material"),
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
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&icon_sampler),
                },
            ],
        });
        let make = |code: String, shared: Option<&wgpu::BindGroupLayout>, samples| {
            let mut groups = vec![
                Some(&context.camera),
                Some(&pose_layout),
                Some(&material_layout),
            ];
            if let Some(shared) = shared {
                groups.push(Some(shared));
            }
            let layout = context.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("coherent metro-marker layouts"),
                    bind_group_layouts: &groups,
                    immediate_size: 0,
                });
            let module = crate::portable_depth::create_with_quality(&context.device, wgpu::ShaderModuleDescriptor {
                    label: Some("actual MetroMarker material families"),
                    source: wgpu::ShaderSource::Wgsl(code.into()),
                },context.shadows);
            use crate::antialiasing::street_variants;
            street_variants::prepare_on(
                &context.adapter, &context.device,
                |role| pipeline(&context.device,context.format,&module,&layout,role,shared.is_some(),samples),
                street_variants::pop,
            )
        };
        let (legacy, mut workers) = make(legacy_code, None, 1);
        let pipelines = source_code.map(|code| {
            let (bank, checks) = make(code, shared, scene.as_ref().unwrap().samples);
            workers.extend(checks);
            bank
        });
        context.loss
            .poll_and_check(&context.device, &context.lighting)?;
        let submission = context.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        context.acknowledged(submission,"complete MetroMarker GPU preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for check in workers {
            check.await?;
        }
        context.loss
            .poll_and_check(&context.device, &context.lighting)?;
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete MetroMarker GPU preparation: {e}");
        }
        let ready = ReadyMetroMarkers {
            owner: s.identity(),
            renderer: context.renderer.clone(),
            generation: context.generation,
            scene,
            source: s.clone(),
            loaded: [None; 8],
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
            _icon_sampler: icon_sampler,
            legacy,
            pipelines,
            frame: Frame::new(),
            plan,
            acknowledged:context.queue.clone(),
        };
        Ok(ready)
    }
}
impl Renderer {
    fn metro_marker_plan(&self,s:&PreparedMetroMarkers)->Result<PreparationPlan>{
        let limits=self.device.limits();
        match self.source_scene.as_ref().map(|s|s.profile()){
            None=>plan_with_entries(s,&limits,&[]),
            Some(SourceProfile::BaseLightingNoPost)=>plan_with_entries(s,&limits,&crate::shared_lighting::layout_entries()),
            Some(SourceProfile::BaseLightingAtmosphereNoPost)=>{
                #[cfg(target_arch="wasm32")]
                let portable=self.device.as_webgpu().is_none();
                #[cfg(not(target_arch="wasm32"))]
                let portable=self.device.adapter_info().backend==wgpu::Backend::Gl;
                if portable{plan_with_entries(s,&limits,&crate::shared_atmosphere::layout_entries_portable())}
                else{plan_with_entries(s,&limits,&crate::shared_atmosphere::layout_entries())}
            }
        }
    }
    pub fn metro_marker_preparation_bytes(&self,s:&PreparedMetroMarkers)->Result<PreparationBytes>{Ok(quoted_bytes(s,self.metro_marker_plan(s)?))}
    pub fn clear_metro_markers(&mut self) {
        if let Some(bank) = &mut self.metro_markers {
            bank.frame.status = Status::default();
        }
    }
    pub fn request_metro_markers(&self,s:&PreparedMetroMarkers)->Result<MetroMarkersRequest>{
        let plan=self.metro_marker_plan(s)?;
        crate::building_plaster_mips::validate_format(self.adapter.get_texture_format_features(mips::FORMAT),self.adapter.get_downlevel_capabilities().flags)?;
        Ok(MetroMarkersRequest{context:Preparation::new(self)?,source:s.clone(),plan})
    }
    pub async fn prepare_metro_markers(&self,s:&PreparedMetroMarkers)->Result<ReadyMetroMarkers>{
        let ready=self.request_metro_markers(s)?.run().await?;ready.check(self)?;Ok(ready)
    }
    pub fn install_metro_markers(
        &mut self,
        ready: ReadyMetroMarkers,
        s: &PreparedMetroMarkers,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "metro-marker prepared asset owner mismatch");
        self.metro_markers = Some(ready);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)] // Same actual-camera/material packet as the other retained families.
    pub fn update_metro_markers(
        &mut self,
        s: &PreparedMetroMarkers,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        dark: f32,
        instances: &[Instance],
    ) -> Result<()> {
        let bank = self
            .metro_markers
            .as_ref()
            .context("stop signs not prepared")?;
        bank.check(self)?;
        ensure!(
            bank.owns(s),
            "metro-marker frame model/catalog owner mismatch"
        );
        let bank = self.metro_markers.as_mut().unwrap();
        let (status, camera) = bank.frame.prepare(
            s,
            &bank.loaded,
            camera,
            aspect,
            street,
            wear,
            dark,
            instances,
        )?;
        if status.visible > 0 && bank.frame.changed {
            let bytes = bank.frame.data.upload(status.visible);
            self.queue.write_buffer(&bank.poses, 0, bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += 1;
            }
        }
        if bank.frame.wear != wear || bank.frame.dark != dark {
            self.queue.write_buffer(
                &bank.material,
                0,
                bytemuck::cast_slice(&[0.69f32, 0.16, wear, 0.025 + 0.43 * dark, 0., 0., 0., 0.]),
            );
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += 32;
                u.1 += 1;
            }
        }
        bank.frame.status = status;
        bank.frame.camera = camera;
        bank.frame.wear = wear;
        bank.frame.dark = dark;
        Ok(())
    }
    /// Cold station completion only; texture arrays and pipelines remain retained.
    pub fn upload_metro_print(
        &mut self,
        source: &PreparedMetroMarkers,
        slot: usize,
        picture: &sop_world::models::metro_markers::Print,
    ) -> Result<()> {
        ensure!(
            slot < 8 && source.owns_print(picture) && picture.station().is_some(),
            "metro print upload owner/slot"
        );
        let bank = self.metro_markers.as_ref().context("metro not prepared")?;
        bank.check(self)?;
        ensure!(bank.owns(source), "metro print model owner");
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cold metro station texture upload"),
            });
        bank.textures
            .upload_pair(&self.device,&self.queue,&mut encoder, source.generic().len() as u32 + slot as u32, picture);
        self.queue.submit([encoder.finish()]);
        self.metro_markers.as_mut().unwrap().loaded[slot] = picture.station();
        Ok(())
    }
    pub fn metro_markers_ready(&self) -> bool {
        self.metro_markers
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    pub fn metro_marker_status(&self) -> Option<Status> {
        self.metro_markers.as_ref().map(|b| b.frame.status)
    }
    pub fn retained_metro_marker_buffer_bytes(&self) -> u64 {
        self.metro_markers
            .as_ref()
            .map_or(0, |b| b.plan.retained_buffers)
    }
    pub fn retained_metro_marker_texture_bytes(&self) -> u64 {
        self.metro_markers.as_ref().map_or(0, |b| b.textures.bytes)
    }
    /// Staging/handles only; immutable CPU pixels/geometry share source owner.
    pub fn retained_metro_marker_cpu_bytes(&self) -> usize {
        self.metro_markers
            .as_ref()
            .map_or(0, ReadyMetroMarkers::retained_cpu_bytes)
    }
    pub(crate) fn check_metro_markers_source(&self, camera: &crate::CameraUniform) -> Result<()> {
        if let Some(b) = &self.metro_markers
            && b.frame.status.visible > 0
        {
            b.check(self)?;
            ensure!(
                b.pipelines.is_some(),
                "metro-marker source camera/profile mismatch"
            );
            b.frame.check_camera(camera)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source() -> PreparedMetroMarkers {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data/centrum_now");
        let index = Arc::new(
            sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap(),
        );
        let catalogue = sop_world::metro_markers::Catalogue::decode(
            index,
            &std::fs::read(root.join("metro.json")).unwrap(),
        )
        .unwrap();
        PreparedMetroMarkers::canonical(&catalogue).unwrap()
    }
    #[test]
    fn actual_assets_bounded_frame_does_not_allocate_and_rejects_foreign_rows() {
        let source = source();
        let plan = plan(&source, &wgpu::Limits::default()).unwrap();
        assert!(plan.retained_textures < 26 * 1024 * 1024);
        let mut gl2=wgpu::Limits{max_storage_buffers_per_shader_stage:0,max_uniform_buffer_binding_size:6272,max_uniform_buffers_per_shader_stage:6,..Default::default()};
        assert_eq!(super::plan(&source,&gl2).unwrap().retained_buffers,plan.retained_buffers);
        let shared=crate::shared_atmosphere::layout_entries_portable();
        gl2.max_sampled_textures_per_shader_stage=14;
        assert!(super::plan_with_entries(&source,&gl2,&shared).is_ok());
        gl2.max_sampled_textures_per_shader_stage=13;
        assert!(super::plan_with_entries(&source,&gl2,&shared).is_err());
        gl2.max_sampled_textures_per_shader_stage=16;
        gl2.max_uniform_buffers_per_shader_stage=5;assert!(super::plan(&source,&gl2).is_err());
        gl2.max_uniform_buffers_per_shader_stage=6;gl2.max_uniform_buffer_binding_size=6271;assert!(super::plan(&source,&gl2).is_err());
        let camera = Camera {
            eye: [-14., 2., 32.],
            target: [-14., 2., 20.],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.2,
        };
        let input = Instance {
            key: 4,
            station: 2,
            root: glam::DMat4::from_translation(glam::dvec3(-14., 0., 28.)).to_cols_array_2d(),
            angle: 0.4,
            detail: true,
            shaft_fade: 0.,
        };
        let mut f = Frame::new();
        let mut loaded = [None; 8];
        loaded[0] = Some(2);
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for i in 0..32 {
            let (s, c) = f
                .prepare(&source, &loaded, camera, 1.5, true, 1., 0.4, &[input])
                .unwrap();
            assert_eq!(f.changed, i == 0);
            f.status = s;
            f.camera = c;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.status.detailed, 1);
        assert_eq!(f.data.poses[0].printed, 6);
        let old = bytemuck::bytes_of(&f.data).to_vec();
        assert!(
            f.prepare(&source, &loaded, camera, 1.5, true, 1., 0., &[input, input])
                .is_err()
        );
        assert_eq!(old, bytemuck::bytes_of(&f.data));
        let (s, _) = f
            .prepare(&source, &[None; 8], camera, 1.5, true, 1., 0., &[input])
            .unwrap();
        assert!(f.changed, "unloading a printed sign changes the GPU pose");
        assert_eq!(s.pending_detail, 1);
        assert!(f.data.poses[0].printed < 6);
        let near = Instance { shaft_fade: 0.94, ..input };
        for street in [true,false] {
            let (s,_) = f.prepare(&source,&loaded,camera,1.5,street,1.,0.,&[near]).unwrap();
            assert_eq!(s.fading,1);
            assert_eq!(f.data.poses[0].relative[3],0.94);
            assert_eq!(f.data.poses[0].world,[-14.,0.,28.,1.]);
        }
        let invalid=Instance{shaft_fade:f32::NAN,..input};
        assert!(f.prepare(&source,&loaded,camera,1.5,true,1.,0.,&[invalid]).is_err());
    }
    #[test]
    fn all_material_profiles_and_storage_validate_without_gpu() {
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
            assert_eq!(m.entry_points.len(), 5);
            let portable=shader_for_storage(p,false).unwrap();
            let module=wgpu::naga::front::wgsl::parse_str(&portable).unwrap_or_else(|e|panic!("{}",e.emit_to_string(&portable)));
            let info=wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::empty()).validate(&module).unwrap();
            let data=module.global_variables.iter().find(|(_,value)|value.name.as_deref()==Some("draw_data")).unwrap().1;
            assert_eq!(data.space,wgpu::naga::AddressSpace::Uniform);
            let wgpu::naga::TypeInner::Struct{ref members,span}=module.types[data.ty].inner else{panic!("actual Metro draw struct")};
            assert_eq!(span,6272);assert_eq!(members[2].offset,128);
            assert!(matches!(module.types[members[2].ty].inner,wgpu::naga::TypeInner::Array{stride:48,..}));
            // The complete installed G3 includes lamp and shadow uniforms, not
            // only the original light/atmosphere pair. Check every group against
            // the actual layout, separately from per-stage device-limit checks.
            let shared=match p{
                None=>Vec::new(),
                Some(SourceProfile::BaseLightingNoPost)=>crate::shared_lighting::layout_entries().to_vec(),
                Some(SourceProfile::BaseLightingAtmosphereNoPost)=>crate::shared_atmosphere::layout_entries().to_vec(),
            };
            let shared_counts=shared.iter().fold([0usize;3],|mut counts,e|{
                match e.ty{
                    wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,..}=>counts[0]+=1,
                    wgpu::BindingType::Texture{..}=>counts[1]+=1,
                    wgpu::BindingType::Sampler(_)=>counts[2]+=1,
                    _=>panic!("unexpected actual Metro coherent binding"),
                }counts
            });
            // The installed layout remains complete. Canonical textureLoad
            // needs no lamp comparison sampler; posed() adds that exact binding
            // only in the later GLES transformation below. Do not equate bound
            // resources with declarations or silently ignore arbitrary gaps.
            let missing=if p==Some(SourceProfile::BaseLightingAtmosphereNoPost){vec![18]}else{Vec::new()};
            let mut declared_shared=shared_counts;
            for binding in &missing{
                let entry=shared.iter().find(|e|e.binding==*binding).unwrap();
                assert!(matches!(entry.ty,wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)));
                declared_shared[2]-=1;
            }
            let expected=[[1,0,0],[1,0,0],[1,3,2],declared_shared];
            let mut declared_bindings=Vec::new();
            let mut actual=[[0usize;3];4];
            for (_,variable) in module.global_variables.iter(){
                let binding=variable.binding.as_ref().expect("actual Metro resource binding");
                let group=usize::try_from(binding.group).unwrap();assert!(group<actual.len());
                let kind=if variable.space==wgpu::naga::AddressSpace::Uniform{0}else{match module.types[variable.ty].inner{wgpu::naga::TypeInner::Image{..}=>1,wgpu::naga::TypeInner::Sampler{..}=>2,_=>panic!("unexpected actual Metro resource kind")}};
                actual[group][kind]+=1;
                if group==3{
                    let entry=shared.iter().find(|e|e.binding==binding.binding).expect("Metro global absent from installed coherent layout");
                    let bound_kind=match entry.ty{wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,..}=>0,wgpu::BindingType::Texture{..}=>1,wgpu::BindingType::Sampler(_)=>2,_=>panic!("unexpected Metro bound kind")};
                    assert_eq!(kind,bound_kind,"Metro declaration/layout kind mismatch");
                    declared_bindings.push(binding.binding);
                }
            }
            assert_eq!(actual,expected,"actual Metro DECLARED camera/draw/material/coherent resource census");
            assert_eq!(shared.iter().filter(|e|!declared_bindings.contains(&e.binding)).map(|e|e.binding).collect::<Vec<_>>(),missing,"exact canonical declaration omissions");
            assert_eq!(shared_counts,match p{None=>[0,0,0],Some(SourceProfile::BaseLightingNoPost)=>[1,2,2],Some(SourceProfile::BaseLightingAtmosphereNoPost)=>[4,10,5]},"actual BOUND coherent layout census");
            let options=wgpu::naga::back::glsl::Options{version:wgpu::naga::back::glsl::Version::Embedded{version:300,is_webgl:true},..Default::default()};
            for entry in &module.entry_points{
                let (active,active_info)=wgpu::naga::back::pipeline_constants::process_overrides(&module,&info,Some((entry.stage,&entry.name)),&Default::default()).unwrap();
                let pipeline=wgpu::naga::back::glsl::PipelineOptions{shader_stage:entry.stage,entry_point:entry.name.clone(),multiview:None};
                let mut output=String::new();
                let unchecked=wgpu::naga::proc::BoundsCheckPolicy::Unchecked;
                let reflection=wgpu::naga::back::glsl::Writer::new(&mut output,&active,&active_info,&options,&pipeline,wgpu::naga::proc::BoundsCheckPolicies{index:unchecked,buffer:unchecked,image_load:unchecked,binding_array:unchecked}).unwrap().write().unwrap();
                assert!(output.starts_with("#version 300 es"));assert!(reflection.texture_mapping.len()<=16);
            }
            for soft in [false,true] {
                let selected=crate::shadow_quality::adapt(portable.clone().into(),soft).unwrap();
                let selected=crate::portable_depth::posed(selected);
                let selected=crate::shadow_quality::portable::adapt_source(selected,&wgpu::Limits::downlevel_webgl2_defaults()).unwrap();
                let module=wgpu::naga::front::wgsl::parse_str(&selected).unwrap_or_else(|e|panic!("{}",e.emit_to_string(&selected)));
                let info=wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::empty()).validate(&module).unwrap();
            let options=wgpu::naga::back::glsl::Options{version:wgpu::naga::back::glsl::Version::Embedded{version:300,is_webgl:true},..Default::default()};
            for entry in &module.entry_points{
                let (active,active_info)=wgpu::naga::back::pipeline_constants::process_overrides(&module,&info,Some((entry.stage,&entry.name)),&Default::default()).unwrap();
                let pipeline=wgpu::naga::back::glsl::PipelineOptions{shader_stage:entry.stage,entry_point:entry.name.clone(),multiview:None};
                let mut output=String::new();
                let unchecked=wgpu::naga::proc::BoundsCheckPolicy::Unchecked;
                let reflection=wgpu::naga::back::glsl::Writer::new(&mut output,&active,&active_info,&options,&pipeline,wgpu::naga::proc::BoundsCheckPolicies{index:unchecked,buffer:unchecked,image_load:unchecked,binding_array:unchecked}).unwrap().write().unwrap();
                assert!(output.starts_with("#version 300 es"));assert!(reflection.texture_mapping.len()<=16);
            }
            }
        }
        assert_eq!(size_of::<Packed>(), 48);
        assert_eq!(size_of::<GpuData>(), 128 + 128 * 48);
        fn compile_send(r: &Renderer, s: &PreparedMetroMarkers) {
            fn send(_: impl Send) {}
            send(r.prepare_metro_markers(s));
        }
        let _ = compile_send;
    }
}
