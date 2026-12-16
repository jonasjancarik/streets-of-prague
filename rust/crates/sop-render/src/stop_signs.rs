//! Retained actual standing StopSign families. Placement and post/falling-body
//! ownership stay with native world/gameplay; this bank does no I/O or glyphs.
crate::antialiasing::visit::fields!(ReadyStopSigns; legacy, pipelines; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
mod filtering;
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
mod residency;
pub(crate) mod shader;
pub use residency::ResidencyStatus;
pub use shader::shader;
pub const MAX_VISIBLE: usize = sop_world::models::stop_bank::CITY_LABEL_SLOTS;
const LEGACY_VISIBLE: usize = 8;
fn pose_bytes(s: &PreparedStopSigns) -> usize {
    64 + 48 * s.visible_capacity()
}
#[derive(Clone, Copy, Debug)]
pub enum Slot {
    Label(usize),
    Print(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub key: u32,
    pub label: usize,
    pub printed: Option<usize>,
}
struct Slots {
    labels: [Option<u32>; MAX_VISIBLE],
    prints: [Option<u32>; sop_world::models::stop_bank::PRINT_SLOTS],
    upload: Arc<std::sync::atomic::AtomicBool>,
}
#[derive(Clone, Copy)]
pub struct Instance {
    pub key: u32,
    /// Actual BusStops pavement/ground root T(x,height,-y), without heading.
    pub root: [[f64; 4]; 4],
    pub angle: f64,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    world: [f32; 4],
    relative: [f32; 4],
    rotation: [f32; 2],
    printed: u32,
    label: u32,
}
const _: () = assert!(size_of::<Packed>() == 48);
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuData {
    projection: [[f32; 4]; 4],
    poses: [Packed; MAX_VISIBLE],
}
const _: () = assert!(size_of::<GpuData>() == 64 + 48 * MAX_VISIBLE);
impl GpuData {
    fn upload(&self, visible: usize) -> &[u8] {
        if visible == 0 {
            &[]
        } else {
            &bytemuck::bytes_of(self)[..64 + 48 * visible]
        }
    }
}
#[derive(Clone, Copy)]
struct Key {
    key: u32,
    tram: bool,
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
    pub keys: [u32; LEGACY_VISIBLE],
}
struct Frame {
    data: GpuData,
    scratch: Vec<Tagged>,
    printed: [bool; MAX_VISIBLE],
    printed_keys: [Option<u32>; MAX_VISIBLE],
    camera: crate::CameraUniform,
    wear: f32,
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            data: bytemuck::Zeroable::zeroed(),
            scratch: Vec::with_capacity(MAX_VISIBLE),
            printed: [false; MAX_VISIBLE],
            printed_keys: [None; MAX_VISIBLE],
            camera: bytemuck::Zeroable::zeroed(),
            wear: 1.,
            status: Status::default(),
        }
    }
    #[cfg(test)]
    fn prepare(
        &mut self,
        keys: &[Key],
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        instances: &[Instance],
    ) -> Result<(Status, [bool; MAX_VISIBLE], crate::CameraUniform)> {
        self.prepare_at(keys, camera, aspect, street, wear, instances, [camera.eye[0], -camera.eye[2]])
    }
    #[allow(clippy::too_many_arguments, reason="Source camPos controls print distance independently of the view matrix")]
    fn prepare_at(
        &mut self,
        keys: &[Key],
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        instances: &[Instance],
        centre: [f64;2],
    ) -> Result<(Status, [bool; MAX_VISIBLE], crate::CameraUniform)> {
        ensure!(
            instances.len() <= MAX_VISIBLE && wear.is_finite() && (0.0..=1.).contains(&wear),
            "stop-sign instance/wear bounds"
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
            "invalid stop-sign camera"
        );
        let eye = glam::DVec3::from_array(camera.eye);
        let forward = (glam::DVec3::from_array(camera.target) - eye)
            .try_normalize()
            .context("zero stop-sign camera direction")?;
        let (p, mut v) = camera.matrices(aspect);
        let absolute = crate::CameraUniform {
            view_projection: (p * v).as_mat4().to_cols_array_2d(),
            eye: [
                camera.eye[0] as f32,
                camera.eye[1] as f32,
                camera.eye[2] as f32,
                1.,
            ],
        };
        v.w_axis = glam::DVec4::W;
        let relative_projection = (p * v).as_mat4();
        ensure!(
            relative_projection.is_finite()
                && bytemuck::cast_slice::<_, f32>(std::slice::from_ref(&absolute))
                    .iter()
                    .all(|v| v.is_finite()),
            "invalid stop-sign camera projection"
        );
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
            let r = glam::DMat3::from_mat4(glam::DMat4::from_cols_array_2d(&s.root));
            ensure!(
                s.root[..3].iter().all(|v| v[3] == 0.)
                    && s.root[3][3] == 1.
                    && s.root[3][..3].iter().all(|v| v.abs() <= 600000.)
                    && r.determinant().is_sign_positive()
                    && (r.transpose()*r).abs_diff_eq(glam::DMat3::IDENTITY, 1e-6),
                "stop sign requires an actual rigid root without scale or reflection"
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
            let p = glam::DVec3::from_array(s.root[3][..3].try_into().unwrap());
            let was = self
                .printed_keys
                .iter()
                .position(|k| *k == Some(s.key))
                .is_some_and(|n| self.printed[n]);
            let radius = if was { 55. } else { 45. };
            let near = street && (p.x - centre[0]).powi(2) + (p.z + centre[1]).powi(2) < radius * radius;
            printed[index] = near;
            status.printed += usize::from(near && key.printed > 0);
            if i < LEGACY_VISIBLE {
                status.keys[i] = s.key;
            }
            // The camera-relative translation is already in the packet. A
            // falling case uses the absolute position lane for its quaternion.
            let r = glam::DMat3::from_mat4(glam::DMat4::from_cols_array_2d(&s.root));
            let turned = r != glam::DMat3::IDENTITY;
            self.scratch.push(Tagged {
                pose: Packed {
                    world: if turned { glam::DQuat::from_mat3(&r).normalize().as_quat().to_array() }
                        else { [p.x as f32, p.y as f32, p.z as f32, 1.] },
                    relative: [
                        (p.x - eye.x) as f32,
                        (p.y - eye.y) as f32,
                        (p.z - eye.z) as f32,
                        f32::from(key.tram) + 2.*f32::from(turned),
                    ],
                    rotation: [s.angle.cos() as f32, s.angle.sin() as f32],
                    printed: if near && key.printed != 0 { key.printed }
                        else if key.tram { sop_world::models::stop_bank::PRINT_SLOTS as u32 + 1 }
                        else { 0 },
                    label: key.label,
                },
                depth: (p - eye).dot(forward),
                order: i,
            });
        }
        // Source transparent symbol sorting, stable for equal-depth inputs.
        self.scratch
            .sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth).then(a.order.cmp(&b.order)));
        self.printed_keys.fill(None);
        for (i, key) in keys.iter().enumerate() {
            self.printed_keys[i] = Some(key.key);
        }
        self.data.projection = relative_projection.to_cols_array_2d();
        for (i, p) in self.scratch.iter().enumerate() {
            self.data.poses[i] = p.pose;
        }
        Ok((status, printed, absolute))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.scratch.capacity() * size_of::<Tagged>()
    }
    fn check_camera(&self, camera: &crate::CameraUniform) -> Result<()> {
        ensure!(
            bytemuck::bytes_of(&self.camera) == bytemuck::bytes_of(camera),
            "stop-sign camera VP/eye/aspect mismatch"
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
pub fn plan(source:&PreparedStopSigns,limits:&wgpu::Limits)->Result<PreparationPlan>{plan_with_entries(source,limits,&crate::shared_atmosphere::layout_entries())}
fn plan_with_entries(source:&PreparedStopSigns,limits:&wgpu::Limits,shared:&[wgpu::BindGroupLayoutEntry])->Result<PreparationPlan>{
    let storage=limits.max_storage_buffers_per_shader_stage!=0;
    let pose_fits=if storage{limits.max_storage_buffer_binding_size>=pose_bytes(source) as u64}else{limits.max_uniform_buffer_binding_size>=pose_bytes(source) as u64};
    // Validate the ACTUAL installed coherent layout, including shadow/lamp
    // buffers absent from this family's WGSL entry-point usage. WGPU counts
    // visible layout entries per stage, not only referenced shader globals.
    let mut uniforms=0;let mut textures=0;let mut samplers=0;
    for stage in [wgpu::ShaderStages::VERTEX,wgpu::ShaderStages::FRAGMENT]{
        let visible=|entry:&&wgpu::BindGroupLayoutEntry|entry.visibility.contains(stage);
        let u=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,..})).count() as u32
            +1+u32::from(stage==wgpu::ShaderStages::FRAGMENT)+u32::from(!storage&&stage==wgpu::ShaderStages::VERTEX);
        let t=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Texture{..})).count() as u32+if stage==wgpu::ShaderStages::FRAGMENT{3}else{0};
        let s=shared.iter().filter(visible).filter(|e|matches!(e.ty,wgpu::BindingType::Sampler(_))).count() as u32+if stage==wgpu::ShaderStages::FRAGMENT{1}else{0};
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
            && limits.max_inter_stage_shader_variables >= 7
            && limits.max_texture_dimension_2d >= 1024
            && limits.max_texture_array_layers >= source.array_capacities().map_or(source.signs().len()+1,|c|c[0].max(c[1])) as u32,
        "stop-sign material/array/pose limits unsupported"
    );
    let buffers =
        (source.vertices().len() * 48 + source.indices().len() * 4 + pose_bytes(source) + 32 + 4)
            as u64;
    let textures = source.gpu_texture_bytes();
    ensure!(
        buffers
            + textures
            + if source.residency() {
                sop_world::models::stop_bank::GPU_UPLOAD_CREDIT
            } else {
                0
            }
            <= if source.residency() {
                sop_world::models::stop_bank::GPU_LIMIT
            } else {
                32 * 1024 * 1024
            },
        "stop-sign retained GPU byte bound"
    );
    Ok(PreparationPlan {
        retained_buffers: buffers,
        retained_textures: textures,
        uploaded_base_bytes: source.textures().iter().map(|t| t.rgba.len() as u64).sum(),
        mip_passes: source.textures().iter().map(|t| t.mip_levels() - 1).sum(),
        temporary_uniform_bytes: crate::building_plaster_mips::NO_FLIP_BYTES,
    })
}
use crate::metro_prepare::{Preparation,Scene};
/// Same resource construction; no Renderer/Game borrow across its real ACK.
pub struct StopSignsRequest{context:Preparation,source:PreparedStopSigns,plan:PreparationPlan,uniform:bool}
#[derive(Clone,Copy,Debug)]
pub struct PreparationBytes{pub candidate_cpu:usize,pub resident_gpu:u64,pub initial_queue_gpu:u64,pub recurring_queue_gpu:u64}
fn quote(s:&PreparedStopSigns,p:PreparationPlan)->PreparationBytes{
    PreparationBytes{candidate_cpu:s.retained_bytes()+size_of::<ReadyStopSigns>()+size_of::<StopSignsRequest>()+2*size_of::<Arc<()>>()
        +2*MAX_VISIBLE*(size_of::<Key>()+size_of::<Instance>())+1024*1024,
        resident_gpu:p.retained_buffers+p.retained_textures,
        initial_queue_gpu:p.uploaded_base_bytes+p.temporary_uniform_bytes+(s.vertices().len()*48+s.indices().len()*4+32)as u64,
        recurring_queue_gpu:pose_bytes(s)as u64+32+80+sop_world::models::stop_bank::GPU_UPLOAD_CREDIT}
}
pub struct ReadyStopSigns {
    owner: ModelIdentity,
    acknowledged:wgpu::Queue,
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
    legacy: [crate::sun_shadows::Pipeline; 5],
    pipelines: Option<[crate::sun_shadows::Pipeline; 5]>,
    frame: Frame,
    plan: PreparationPlan,
    slots: Option<Slots>,
}
impl ReadyStopSigns {
    pub fn acknowledges(&self,queue:&wgpu::Queue)->bool{self.acknowledged==*queue}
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
    r: &Preparation,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    role: usize,
    source: bool,
    samples: u32,
) -> crate::sun_shadows::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2,4=>Uint32];
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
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
fn shader_for_pose(profile:Option<SourceProfile>,uniform:bool)->Result<String>{
    let source=shader(profile)?;if !uniform{return Ok(source);}
    let from="@group(1) @binding(0) var<storage,read> draw_data:DrawData;";
    ensure!(source.matches(from).count()==1,"StopSign pose shader declaration moved");
    Ok(source.replace(from,"@group(1) @binding(0) var<uniform> draw_data:DrawData;"))
}
impl StopSignsRequest{
    pub async fn run(self)->Result<ReadyStopSigns>{
        let Self{context,source,plan,uniform}=self;context.run_stops(&source,plan,uniform).await
    }
}
impl Preparation{
    async fn run_stops(&self,s:&PreparedStopSigns,plan:PreparationPlan,uniform:bool)->Result<ReadyStopSigns>{
        self.loss.poll_and_check(&self.device,&self.lighting)?;
        let scene=self.scene.clone();let shared=self.shared.as_ref();
        let legacy_code = shader_for_pose(None,uniform)?.replace(
            "array<Pose,8>",
            &format!("array<Pose,{}>", s.visible_capacity()),
        );
        let source_code = scene
            .as_ref()
            .map(|scene| {
                shader_for_pose(Some(scene.profile),uniform).map(|code| {
                    code.replace(
                        "array<Pose,8>",
                        &format!("array<Pose,{}>", s.visible_capacity()),
                    )
                })
            })
            .transpose()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cold StopSign mip/resource preparation"),
            });
        let textures = mips::prepare(&self.device,&self.queue, s, &mut encoder)?;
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
            size: pose_bytes(s) as u64,
            usage: if uniform{wgpu::BufferUsages::UNIFORM}else{wgpu::BufferUsages::STORAGE} | wgpu::BufferUsages::COPY_DST,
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
                        ty: if uniform{wgpu::BufferBindingType::Uniform}else{wgpu::BufferBindingType::Storage { read_only: true }},
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(pose_bytes(s) as u64),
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
                        texture_entry(2, wgpu::TextureViewDimension::D2Array),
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
            anisotropy_clamp: self.filtering.authored(4),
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
                Some(&self.camera),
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
            let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                    label: Some("actual StopSign material families"),
                    source: wgpu::ShaderSource::Wgsl(code.into()),
                },self.shadows);
            use crate::antialiasing::street_variants;
            street_variants::prepare_on(
                &self.adapter, &self.device,
                |role| pipeline(self, &module, &layout, role, shared.is_some(), samples),
                street_variants::pop,
            )
        };
        let (legacy, mut workers) = make(legacy_code, None, 1);
        let pipelines = source_code.map(|code| {
            let (bank, checks) = make(code, shared, scene.as_ref().unwrap().samples);
            workers.extend(checks);
            bank
        });
        self.loss
            .poll_and_check(&self.device, &self.lighting)?;
        let submission = self.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.acknowledged(submission,"complete StopSign GPU acknowledgement").await?;
        let validation = validation.await;
        let oom = oom.await;
        for check in workers {
            check.await?;
        }
        self.loss
            .poll_and_check(&self.device, &self.lighting)?;
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete StopSign GPU preparation: {e}");
        }
        let mut keys: Vec<Key> = s
            .signs()
            .iter()
            .map(|s| Key {
                tram: false,
                key: s.key,
                printed: textures.layers[s.print_texture],
                label: textures.layers[s.label_texture],
            })
            .collect();
        if s.residency() {
            keys.reserve(MAX_VISIBLE);
        }
        let ready = ReadyStopSigns {
            owner: s.identity(),
            acknowledged:self.queue.clone(),
            renderer: self.renderer.clone(),
            generation: self.generation,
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
            slots: s.residency().then(|| {
                let upload = Arc::new(std::sync::atomic::AtomicBool::new(true));
                let done = upload.clone();
                self.queue.on_submitted_work_done(move || {
                    done.store(false, std::sync::atomic::Ordering::Release)
                });
                Slots {
                    labels: [None; MAX_VISIBLE],
                    prints: [None; sop_world::models::stop_bank::PRINT_SLOTS],
                    upload,
                }
            }),
        };
        Ok(ready)
    }
}
impl Renderer{
    pub fn stop_sign_preparation_bytes(&self,s:&PreparedStopSigns)->Result<PreparationBytes>{Ok(quote(s,self.stop_sign_plan(s)?))}
    fn stop_sign_plan(&self,s:&PreparedStopSigns)->Result<PreparationPlan>{
        let limits=self.device.limits();
        #[cfg(target_arch="wasm32")]let portable=self.device.as_webgpu().is_none();
        #[cfg(not(target_arch="wasm32"))]let portable=self.device.adapter_info().backend==wgpu::Backend::Gl;
        let entries=if self.source_scene.as_ref().is_some_and(|s|s.profile()==SourceProfile::BaseLightingAtmosphereNoPost){
            if portable{crate::shared_atmosphere::layout_entries_portable().to_vec()}else{crate::shared_atmosphere::layout_entries().to_vec()}
        }else{crate::shared_lighting::layout_entries().to_vec()};
        plan_with_entries(s,&limits,&entries)
    }
    pub fn request_stop_signs(&self,s:&PreparedStopSigns)->Result<StopSignsRequest>{
        let plan=self.stop_sign_plan(s)?;
        crate::building_plaster_mips::validate_format(self.adapter.get_texture_format_features(mips::FORMAT),self.adapter.get_downlevel_capabilities().flags)?;
        Ok(StopSignsRequest{context:Preparation::new(self)?,source:s.clone(),plan,uniform:self.device.limits().max_storage_buffers_per_shader_stage==0})
    }
    pub async fn prepare_stop_signs(&self,s:&PreparedStopSigns)->Result<ReadyStopSigns>{let ready=self.request_stop_signs(s)?.run().await?;ready.check(self)?;Ok(ready)}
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
        aspect: f32,
        street: bool,
        wear: f32,
        instances: &[Instance],
    ) -> Result<()> {
        self.update_stop_signs_at(s, camera, aspect, street, wear, instances, [camera.eye[0], -camera.eye[2]])
    }
    #[allow(clippy::too_many_arguments, reason="Keep lens and map centre distinct for chase views")]
    fn update_stop_signs_at(
        &mut self,
        s: &PreparedStopSigns,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        instances: &[Instance],
        centre: [f64;2],
    ) -> Result<()> {
        let bank = self
            .stop_signs
            .as_ref()
            .context("stop signs not prepared")?;
        bank.check(self)?;
        ensure!(bank.owns(s), "stop-sign frame model/catalog owner mismatch");
        ensure!(
            instances.len() <= s.visible_capacity(),
            "stop sign actual profile capacity"
        );
        let bank = self.stop_signs.as_mut().unwrap();
        let (status, printed, camera) = bank
            .frame
            .prepare_at(&bank.keys, camera, aspect, street, wear, instances, centre)?;
        if status.visible > 0 {
            let bytes = bank.frame.data.upload(status.visible);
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
        bank.frame.camera = camera;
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
                b.pipelines.is_some(),
                "stop-sign source camera/profile mismatch"
            );
            b.frame.check_camera(camera)?;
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
            tram: false,
            key: 70,
            printed: 1,
            label: 0,
        }]
    }
    fn instance(key: u32, x: f64) -> Instance {
        Instance {
            key,
            root: glam::DMat4::from_translation(glam::dvec3(x, 15.259, 0.)).to_cols_array_2d(),
            angle: 1.468526094444659,
        }
    }
    #[test]
    fn printed_distances_use_the_map_centre_but_projection_uses_the_lens() {
        let mut f=Frame::new();
        for (x, at, printed) in [(50.,10.,1),(10.,-50.,0)] {
            let (s,_,lens)=f.prepare_at(&key(),camera(),1.5,true,1.,&[instance(70,x)],[at,0.]).unwrap();
            assert_eq!(s.printed,printed);
            assert_eq!(lens.eye[0], camera().eye[0] as f32);
            assert_eq!(f.data.poses[0].world[0], x as f32);
        }
    }
    #[test]
    fn falling_case_uses_rigid_delta_for_both_camera_modes_and_refuses_shear() {
        let mut f=Frame::new();
        let mut keys=key();
        let mut s=instance(70, 5.);
        let q=glam::DQuat::from_rotation_x(1.3);
        s.root=glam::DMat4::from_rotation_translation(q,glam::dvec3(5.,15.,-3.)).to_cols_array_2d();
        for tram in [false,true] {
            keys[0].tram=tram;
            for street in [false,true] {
                f.prepare(&keys,camera(),1.5,street,1.,&[s]).unwrap();
                let p=f.data.poses[0];
                assert_eq!(p.relative[3],2.+f32::from(tram));
                assert!(glam::Quat::from_array(p.world).abs_diff_eq(q.as_quat(),1e-6));
            }
        }
        let mut mirror=s;
        mirror.root[0][0]= -1.;
        assert!(f.prepare(&keys,camera(),1.5,true,1.,&[mirror]).is_err());
        s.root[0][1]=0.1;
        assert!(f.prepare(&keys,camera(),1.5,true,1.,&[s]).is_err());
    }
    #[test]
    fn tram_fallback_cannot_alias_a_live_bus_print_or_label_slot() {
        let mut f = Frame::new();
        let mut k = key();
        k[0].tram = true;
        let fallback = sop_world::models::stop_bank::PRINT_SLOTS as u32 + 1;
        for (street, x, print, expected) in [(true,12.,0,fallback),(true,12.,1,1),
            (true,57.,1,fallback),(false,12.,1,fallback)] {
            k[0].printed = print;
            let (s,_,_) = f.prepare(&k,camera(),1.5,street,1.,&[instance(70,x)]).unwrap();
            let pose = f.data.poses[0];
            assert_eq!(pose.relative[3], 1.);
            assert_eq!(pose.label, 0);
            assert_eq!(pose.printed, expected);
            assert_eq!(s.printed, usize::from(expected==1));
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
                .prepare(&key(), camera(), 1.5, street, 1., &[instance(70, x)])
                .unwrap();
            f.status = s;
            f.printed = p;
            f.camera = eye;
            assert_eq!(s.printed, usize::from(want));
            assert_eq!(f.data.poses[0].printed, u32::from(want));
            assert_eq!(
                f.data.poses[0].rotation,
                [
                    1.468526094444659f64.cos() as f32,
                    1.468526094444659f64.sin() as f32
                ]
            );
        }
        let (s, p, _) = f.prepare(&key(), camera(), 1.5, true, 1., &[]).unwrap();
        assert_eq!(s.visible, 0);
        assert!(!p[0]);
    }
    #[test]
    fn bounded_packets_sort_transparent_symbols_and_preserve_last_data_on_rejection() {
        let keys: Vec<_> = (0..MAX_VISIBLE)
            .map(|i| Key {
                tram: false,
                key: i as u32,
                printed: i as u32 + 1,
                label: i as u32,
            })
            .collect();
        let mut input: Vec<_> = (0..MAX_VISIBLE)
            .map(|i| instance(i as u32, i as f64 + 1.))
            .collect();
        let mut f = Frame::new();
        let bytes = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            let (s, p, eye) = f.prepare(&keys, camera(), 1.5, false, 1., &input).unwrap();
            f.status = s;
            f.printed = p;
            f.camera = eye;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), bytes);
        assert_eq!(f.data.poses[0].world[0], MAX_VISIBLE as f32);
        let old = bytemuck::bytes_of(&f.data).to_vec();
        for edit in 0..4 {
            let mut bad = input[0];
            match edit {
                0 => bad.key = 999,
                1 => bad.root[0][0] = 1.35,
                2 => bad.angle = f64::NAN,
                _ => bad.root[3][0] = f64::INFINITY,
            };
            assert!(f.prepare(&keys, camera(), 1.5, true, 1., &[bad]).is_err());
        }
        assert!(
            f.prepare(&keys, camera(), 1.5, true, 1., &[input[0], input[0]])
                .is_err()
        );
        assert!(f.prepare(&keys, camera(), 1.5, true, -1., &input).is_err());
        assert_eq!(bytemuck::bytes_of(&f.data), old);
    }
    #[test]
    fn actual_centrum_camera_preserves_authored_insert_gaps_without_absolute_vp_cancellation() {
        // Actual monday-third capture1796075403521-10800, not a pixel oracle.
        let camera = Camera {
            eye: [-1099.0589493618975, 17.594911415487072, -691.9806749327149],
            target: [-1099.0589493618975, 16.219911415487072, -699.5806749327149],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.2,
        };
        let root = glam::dvec3(-1099.408949361919, 15.259113590901878, -704.060680257653);
        let input = Instance {
            key: 70,
            root: glam::DMat4::from_translation(root).to_cols_array_2d(),
            angle: 1.3859440023513159,
        };
        let mut f = Frame::new();
        let (s, p, c) = f.prepare(&key(), camera, 1.5, true, 1., &[input]).unwrap();
        f.status = s;
        f.printed = p;
        f.camera = c;
        f.check_camera(&crate::CameraUniform::new(camera, 1.5))
            .unwrap();
        assert!(
            f.check_camera(&crate::CameraUniform::new(camera, 1.6))
                .is_err()
        );
        let mut other = c;
        other.view_projection[0][0] += 0.01;
        assert!(f.check_camera(&other).is_err());
        let before = bytemuck::bytes_of(&f.data).to_vec();
        for aspect in [0., f32::NAN] {
            assert!(
                f.prepare(&key(), camera, aspect, true, 1., &[input])
                    .is_err()
            );
        }
        assert_eq!(bytemuck::bytes_of(&f.data), before);
        let raw = include_bytes!("../../../assets/stop-signs-geometry-v1.bin");
        let vertices: Vec<_> = raw[56..56 + 344 * 48]
            .as_chunks::<48>()
            .0
            .iter()
            .map(|p| bytemuck::pod_read_unaligned::<sop_world::models::stop_signs::Vertex>(p))
            .collect();
        let indices: Vec<_> = raw[56 + 344 * 48..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p) as usize)
            .collect();
        let pose = f.data.poses[0];
        let cs = [-pose.rotation[1], pose.rotation[0]];
        let turn =
            |p: glam::Vec3| glam::vec3(cs[0] * p.x + cs[1] * p.z, p.y, -cs[1] * p.x + cs[0] * p.z);
        let side = turn(glam::Vec3::Z)
            .as_dvec3()
            .dot(glam::DVec3::from_array(camera.eye) - root)
            .signum() as f32;
        let vp = glam::Mat4::from_cols_array_2d(&f.data.projection);
        let old = glam::Mat4::from_cols_array_2d(&c.view_projection);
        let (p, v) = camera.matrices(1.5);
        let reference = p * v;
        let relative = glam::Vec3::from_array(pose.relative[..3].try_into().unwrap());
        let mut old_error = 0f64;
        let mut relative_error = 0f64;
        let mut checked = 0;
        for vertex in vertices
            .iter()
            .filter(|v| v.role == 1 && v.normal[2] * side > 0.99)
        {
            let point = glam::Vec3::from_array(vertex.position);
            let backing = indices[..432]
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|t| {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| vertices[i]);
                    if a.normal[2] * side < 0.99 {
                        return None;
                    }
                    let lo = glam::Vec3::from(a.position)
                        .min(b.position.into())
                        .min(c.position.into());
                    let hi = glam::Vec3::from(a.position)
                        .max(b.position.into())
                        .max(c.position.into());
                    (point.x >= lo.x
                        && point.x <= hi.x
                        && point.y >= lo.y
                        && point.y <= hi.y
                        && (point.z - a.position[2]) * side > 0.)
                        .then_some(a.position[2])
                })
                .min_by(|a, b| ((point.z - a) * side).total_cmp(&((point.z - b) * side)))
                .expect("actual backing rectangle");
            let gap = (point.z - backing) * side;
            assert!(
                gap > 0.0009 && gap < 0.0016,
                "authored1/1.5mm gap unchanged"
            );
            let clip = |point| {
                let c = vp * (turn(point) + relative).extend(1.);
                c / c.w
            };
            let front = clip(point);
            let back = clip(glam::vec3(point.x, point.y, backing));
            assert!(
                front.z < back.z,
                "actual authored insert must stay in front"
            );
            let exact = reference * (root + turn(point).as_dvec3()).extend(1.);
            let exact = exact / exact.w;
            let previous = old * (root.as_vec3() + turn(point)).extend(1.);
            let previous = previous / previous.w;
            old_error = old_error.max((previous.as_dvec4() - exact).abs().max_element());
            relative_error = relative_error.max((front.as_dvec4() - exact).abs().max_element());
            checked += 1;
        }
        assert_eq!(checked, 12);
        assert!(
            relative_error < old_error,
            "camera-relative projection must remove the demonstrated large-coordinate cancellation"
        );
    }
    #[test]
    fn complete_family_shaders_storage_and_literal_mip_pass_validate_without_device() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = shader_for_pose(profile,true)
                .unwrap()
                .replace("array<Pose,8>", &format!("array<Pose,{MAX_VISIBLE}>"));
            let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            let data=module.global_variables.iter().find(|(_,v)|v.name.as_deref()==Some("draw_data")).unwrap().1;
            assert_eq!(data.space,wgpu::naga::AddressSpace::Uniform);
            let draw = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("DrawData"))
                .unwrap()
                .1;
            assert!(matches!(
                draw.inner,
                wgpu::naga::TypeInner::Struct { span: 6208, .. }
            ));
            let wgpu::naga::TypeInner::Struct{ref members,..}=draw.inner else{unreachable!()};
            assert_eq!(members[1].offset,64);
            assert!(matches!(module.types[members[1].ty].inner,wgpu::naga::TypeInner::Array{stride:48,..}));
        }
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
            assert_eq!(*span, 48);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 16, 32, 40, 44]
            );
            let draw = m
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("DrawData"))
                .unwrap()
                .1;
            let wgpu::naga::TypeInner::Struct { members, span } = &draw.inner else {
                panic!("draw layout")
            };
            assert_eq!(*span, 448);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 64]
            );
        }
        assert_eq!(size_of::<Packed>(), 48);
        assert_eq!(std::mem::offset_of!(Packed, printed), 40);
        assert_eq!(size_of::<GpuData>(), 6208);
        let frame = Frame::new();
        assert_eq!(frame.data.upload(0).len(), 0);
        assert_eq!(frame.data.upload(1).len(), 112);
        assert_eq!(frame.data.upload(8).len(), 448);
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
