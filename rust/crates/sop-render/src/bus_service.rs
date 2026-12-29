//! Shared Source procedural bus geometry and bounded caption residency. The
//! complete compressed catalogue stays CPU-owned; one binding serves all64 slots.
crate::antialiasing::visit::fields!(ReadyBuses; opaque, glass; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    bus_service::{CaptionSet, PreparedBuses, RESIDENT_SETS, Vertex},
};
use std::{mem::size_of, ops::Range, sync::Arc};

pub const MAX_INSTANCES: usize = 1024 * 7;
pub const POSE_BYTES:usize=368;
pub const ENVIRONMENT_CPU_BYTES:usize=2*size_of::<Arc<()>>();
pub const PICTURE_CPU_BYTES:usize=MAX_INSTANCES*(POSE_BYTES+size_of::<Instance>())+64*1024;
const DRAWS: usize = 8;
fn shadow_draws(pass: crate::sun_shadows::VehicleShadow) -> impl Iterator<Item=usize> {
    (0..DRAWS - 1).filter(move |&d| {
        pass == crate::sun_shadows::VehicleShadow::Sun || !matches!(d, 2 | 5)
    })
}
const GPU_LIMIT: u64 = 64 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub id: u64,
    pub kind: u32,
    pub surface: u32,
    pub slot: Option<u32>,
    pub route: usize,
    pub lamps: u32,
    pub model: [[f64; 4]; 4],
    pub doors: [f32; 4],
    pub dents: crate::city_cars::near::dents::Dents,
}
/// Same Source restored-bus picture in both hosts. Saved cars have no Car.line,
/// caption lease, scheduled run or invented donor/passengers.
pub struct RestoredInput<'a>{
    pub id:sop_core::city_identity::CityActorId,pub car:&'a sop_core::driving::Car,
    pub pose:sop_core::presentation::Transform,pub controlled:bool,pub driver:bool,
    pub camera:sop_core::Camera,pub detail:bool,pub reach:f64,pub night:bool,
    pub cockpit:Option<sop_core::city_identity::CityActorId>,
}
pub fn restored_picture(i:RestoredInput<'_>)->Result<[Option<Instance>;3]>{
    restored_picture_after(i, false)
}
pub fn restored_picture_after(i:RestoredInput<'_>, previous:bool)->Result<[Option<Instance>;3]>{
    use crate::city_cars::fleet::{Mode, View};
    let c=i.car;
    ensure!(matches!(c.body_key(),"bus"|"minibus")&&i.reach.is_finite()&&i.reach>0.,"actual restored bus picture class/detail");
    let mode=Mode::owned(i.controlled);
    let close=View{eye:i.camera.eye,detail:i.detail,reach:i.reach}.close(c,mode,previous,i.cockpit==Some(i.id));
    let base=Instance{dents:crate::city_cars::near::dents::Dents::from_car(c),id:i.id.encoded(),kind:usize::from(c.body_key()=="minibus")as u32,surface:if close{1}else{0},slot:None,route:0,
        lamps:if c.burnt==Some(true){128}else{0}+mode.lamps(c,i.night),
        model:i.pose.render_matrix_f64().to_cols_array_2d(),doors:c.door.map_or([0.;4],|d|d[..4].try_into().unwrap())};
    Ok([Some(base),(close&&i.cockpit!=Some(i.id)).then_some(Instance{surface:2,..base}),(close&&i.driver).then_some(Instance{surface:3,..base})])
}
/// Exact immutable existing full-family allocation recipe, before GPU work.
pub fn source_gpu_bytes(source:&PreparedBuses)->u64{
    let geometry=source.pages.iter().chain(std::iter::once(&source.driver)).map(|m|m.vertices.len()*52+m.indices.len()*4).sum::<usize>()+4*52+6*4;
    (geometry+MAX_INSTANCES*POSE_BYTES+size_of::<Fittings>())as u64+caption_gpu_bytes()
}
/// The retained caption arrays (labels + roofs, full mips) inside that
/// recipe. They are created without contents; `upload_bus_caption` is their
/// only writer and counts every filled slot in `Status::resident_caption_sets`.
pub fn caption_gpu_bytes()->u64{texture_bytes(512,64,RESIDENT_SETS*2)+texture_bytes(256,128,RESIDENT_SETS)+texture_bytes(176,64,RESIDENT_SETS)}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    doors: [f32; 4],
    control: [f32; 4],
    driver_dent:[f32;4],
    blows:crate::city_cars::near::dents::Dents,
}
const _:()=assert!(size_of::<Packed>()==POSE_BYTES);
const _:()=assert!(std::mem::offset_of!(Packed,doors)==64&&std::mem::offset_of!(Packed,control)==80&&std::mem::offset_of!(Packed,driver_dent)==96&&std::mem::offset_of!(Packed,blows)==112);
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Fittings {
    boards: [[[f32; 4]; 4]; 10],
    drivers: [[[f32; 4]; 4]; 2],
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub cockpit: Option<u64>,
    pub instances: usize,
    pub actors: usize,
    pub resident_caption_sets: usize,
    pub sequence: u64,
    pub buffer_bytes: u64,
    pub texture_bytes: u64,
}
struct Frame {
    rows: Vec<Packed>,
    input: Vec<Instance>,
    ranges: [Range<u32>; DRAWS],
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            rows: Vec::with_capacity(MAX_INSTANCES),
            input: Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
        }
    }
    fn prepare(
        &mut self,
        source: &PreparedBuses,
        slots: &[Option<usize>; RESIDENT_SETS],
        input: &[Instance],
        cockpit: Option<u64>,
    ) -> Result<bool> {
        ensure!(
            input.len() <= MAX_INSTANCES && self.status.sequence < u64::MAX,
            "bus pose capacity/sequence"
        );
        for (n, i) in input.iter().enumerate() {
            i.dents.validate()?;
            ensure!(
                i.id >> 32 > 0
                    && i.kind < 2
                    && i.lamps < crate::car_environment::frame::PACKED_LIMIT
                    && i.surface <= 7 && (i.surface!=7 || i.kind==0)
                    && i.route < source.metadata.captions.routes.len()
                    && i.slot
                        .is_none_or(|slot| slot < RESIDENT_SETS as u32
                            && slots[slot as usize] == Some(i.route))
                    && (i.surface < 4 || i.slot.is_some())
                    && i.doors
                        .iter()
                        .all(|v| v.is_finite() && (0. ..=1.45).contains(v)),
                "actual bus/slot/caption pose association"
            );
            ensure!(
                !input[..n]
                    .iter()
                    .any(|j| j.id == i.id && j.surface == i.surface),
                "duplicate actual bus body part"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            ensure!(
                i.model
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e7)
                    && (m.determinant() - 1.).abs() < 1e-5
                    && (m.x_axis.length() - 1.).abs() < 1e-5
                    && (m.y_axis.length() - 1.).abs() < 1e-5
                    && (m.z_axis.length() - 1.).abs() < 1e-5
                    && m.w_axis.w == 1.,
                "actual unscaled rigid bus transform"
            );
            if i.surface==3{let at=source.metadata.bodies[i.kind as usize].pages[1].driver_seat.context("actual bus driver seat")?;i.dents.seat(at[0],at[1],at[2],at[3])?;}
        }
        if let Some(id)=cockpit{
            ensure!(id>>32>0&&input.iter().any(|i|i.id==id&&i.surface==1)&&!input.iter().any(|i|i.id==id&&matches!(i.surface,2|3)),"actual Bus cockpit requires its same street body without own glass/donor");
        }
        if self.input == input && self.status.cockpit==cockpit {
            return Ok(false);
        }
        self.rows.clear();
        for draw in 0..DRAWS {
            let first = self.rows.len() as u32;
            for i in input.iter().filter(|i| draw_of(i) == draw) {
                let donor=if i.surface==3{let at=source.metadata.bodies[i.kind as usize].pages[1].driver_seat.expect("validated actual donor seat");i.dents.seat(at[0],at[1],at[2],at[3]).expect("validated actual donor dent")}else{[0.,1.]};
                self.rows.push(Packed {
                    blows:i.dents,
                    driver_dent:[donor[0] as f32,donor[1] as f32,f32::from(i.surface>=4 && input.iter().any(|b|b.id==i.id && b.surface==1)),0.],
                    model: i.model.map(|c| c.map(|v| v as f32)),
                    doors: i.doors,
                    control: [
                        i.kind as f32,
                        i.surface as f32,
                        i.slot.unwrap_or(0) as f32,
                        i.lamps as f32,
                    ],
                });
            }
            self.ranges[draw] = first..self.rows.len() as u32;
        }
        self.input.clear();
        self.input.extend_from_slice(input);
        self.status.sequence += 1;
        self.status.cockpit=cockpit;
        self.status.instances = input.len();
        self.status.actors = input
            .iter()
            .enumerate()
            .filter(|(n, i)| !input[..*n].iter().any(|j| j.id == i.id))
            .count();
        Ok(true)
    }
}
fn draw_of(i: &Instance) -> usize {
    if i.surface >= 4 {
        7
    } else if i.surface == 3 {
        6
    } else {
        i.kind as usize * 3 + i.surface as usize
    }
}
pub struct ReadyBuses {
    environment:Arc<()>,
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: crate::road_pose::Bank,
    _fittings: wgpu::Buffer,
    bind: wgpu::BindGroup,
    labels: wgpu::Texture,
    roofs: wgpu::Texture,
    rears: wgpu::Texture,
    opaque: crate::sun_shadows::Pipeline,
    glass: crate::sun_shadows::Pipeline,
    ranges: [Range<u32>; DRAWS],
    slots: [Option<usize>; RESIDENT_SETS],
    frame: Frame,
}
impl ReadyBuses {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.poses.buffer_bytes()+self.poses.texture_bytes()}
    pub(crate) fn cockpit_id(&self)->Option<u64>{self.frame.status.cockpit}
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(Arc::ptr_eq(&self.environment,&r.car_environment()?.token),"bus car environment owner replaced");
        let s = r.source_scene.as_ref().context("bus Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, s.city_token())
                && self.samples == s.sample_count(),
            "bus GPU/scene ownership"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.frame.rows.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_bind_group(3, shared, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for glass in [false, true] {
            for d in 0..DRAWS {
                if self.frame.ranges[d].is_empty() || (d == 2 || d == 5) != glass {
                    continue;
                }
                p.set_pipeline(if glass || d == 7 {
                    &self.glass
                } else {
                    &self.opaque
                });
                p.draw_indexed(self.ranges[d].clone(), 0, self.frame.ranges[d].clone());
                stats.actor_draws += 1;
                stats.triangles += u64::from(self.ranges[d].end - self.ranges[d].start)
                    * u64::from(self.frame.ranges[d].end - self.frame.ranges[d].start)
                    / 3;
            }
        }
    }
    pub(crate) fn draw_vehicle_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
        pass: crate::sun_shadows::VehicleShadow,
    ) {
        if self.frame.rows.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for material in pass.materials() {
            let glass = material == 1;
            // car.ts board() adds the last draw to the ordinary scene only.
            for d in shadow_draws(pass) {
                if self.frame.ranges[d].is_empty() || (d == 2 || d == 5) != glass {
                    continue;
                }
                p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if glass {
                    &self.glass
                } else {
                    &self.opaque
                }));
                p.draw_indexed(self.ranges[d].clone(), 0, self.frame.ranges[d].clone());
                stats.actor_draws += 1;
                stats.triangles += u64::from(self.ranges[d].end - self.ranges[d].start)
                    * u64::from(self.frame.ranges[d].end - self.frame.ranges[d].start)
                    / 3;
            }
        }
    }
}
pub fn shader() -> Result<String> {
    let s = source_shaders::vehicle_atmosphere()?;
    let at = s
        .find("@vertex fn vs_main")
        .context("bus Source shader seam")?;
    Ok(format!(
        "{}\n{}\n{}\n{}\n{}",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        crate::city_cars::near::dents::WGSL.replace("@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;", "").replace("dents_bank[instance].rows","bus_poses[instance].blows.rows"),
        include_str!("bus_service.wgsl"),
        crate::car_environment::frame::wgsl(),crate::source_wear::WGSL
    ))
}

fn texture_bytes(w: u32, h: u32, layers: usize) -> u64 {
    (0..(w.max(h).ilog2() + 1))
        .map(|m| u64::from((w >> m).max(1) * (h >> m).max(1)) * layers as u64 * 4)
        .sum()
}
fn texture(r: &Renderer, w: u32, h: u32, layers: usize) -> wgpu::Texture {
    r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained actual bus captions"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: layers as u32,
        },
        mip_level_count: w.max(h).ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    glass: bool,
    body_depth: &std::sync::OnceLock<wgpu::RenderPipeline>,
) -> crate::sun_shadows::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32];
    crate::sun_shadows::Pipeline::vehicle(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source shared procedural bus"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_bus"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 52,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_bus"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!glass),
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
        }, Some(body_depth))
}
impl Renderer {
    pub async fn prepare_buses(&self, source: &PreparedBuses) -> Result<ReadyBuses> {
        let environment=self.car_environment()?;
        let scene = self.source_scene.as_ref().context("bus Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "bus Source profile"
        );
        let mode=crate::road_pose::Mode::for_renderer(self);
        let limits = self.device.limits();
        ensure!(
            limits.max_texture_array_layers >= RESIDENT_SETS as u32 * 2
                && limits.max_texture_dimension_2d >= 512
                && limits.max_inter_stage_shader_variables>=12
                && limits.max_sampled_textures_per_shader_stage>=15
                && limits.max_samplers_per_shader_stage>=6
                && (mode==crate::road_pose::Mode::UintTexture||limits.max_storage_buffers_per_shader_stage>=1
                && limits.max_storage_buffer_binding_size>=(MAX_INSTANCES*POSE_BYTES)as u64)
                && limits.max_uniform_buffer_binding_size>=size_of::<Fittings>()as u64,
            "actual adapter bus caption array capacity"
        );
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut ranges: [Range<u32>; DRAWS] = std::array::from_fn(|_| 0..0);
        for kind in 0..2 {
            for fitted in [false, true] {
                let p = &source.pages[kind * 2 + usize::from(fitted)];
                let meta = &source.metadata.bodies[kind].pages[usize::from(fitted)];
                let base = vertices.len() as u32;
                vertices.extend_from_slice(&p.vertices);
                let first = indices.len() as u32;
                indices.extend(p.indices.iter().map(|i| base + i));
                if fitted {
                    for group in &meta.groups {
                        ranges[kind * 3 + 1 + group.material] = (first + group.start as u32)
                            ..(first + (group.start + group.count) as u32);
                    }
                } else {
                    ranges[kind * 3] = first..indices.len() as u32;
                }
            }
        }
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&source.driver.vertices);
        let first = indices.len() as u32;
        indices.extend(source.driver.indices.iter().map(|i| base + i));
        ranges[6] = first..indices.len() as u32;
        let base = vertices.len() as u32;
        for p in [
            [-0.5, -0.5, 0.],
            [0.5, -0.5, 0.],
            [0.5, 0.5, 0.],
            [-0.5, 0.5, 0.],
        ] {
            vertices.push(Vertex {
                position: p,
                normal: [0., 0., 1.],
                colour: [1.; 3],
                hinge: [0.; 3],
                painted: 0.,
            });
        }
        let first = indices.len() as u32;
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        ranges[7] = first..indices.len() as u32;
        let fittings = Fittings {
            boards: std::array::from_fn(|n| {
                let b = &source.metadata.bodies[usize::from((3..9).contains(&n))];
                let a = match n{
                    9=>b.rear,8=>b.street_roof,6|7=>b.street_boards[n-6],
                    2|5=>b.roof,_=>b.boards[n%3]
                };
                glam::Mat4::from_cols_array(&a.map(|v| v as f32)).to_cols_array_2d()
            }),
            drivers: std::array::from_fn(|n| {
                let s = source.metadata.bodies[n].pages[1].driver_seat.unwrap();
                let scale = 1.01f64.min((s[3] - 0.115 - s[1]) / source.metadata.driver.height);
                glam::Mat4::from_scale_rotation_translation(
                    glam::Vec3::splat(scale as f32),
                    glam::Quat::IDENTITY,
                    glam::Vec3::new(s[0] as f32, s[1] as f32, s[2] as f32),
                )
                .to_cols_array_2d()
            }),
        };
        let buffer_bytes = (vertices.len() * 52
            + indices.len() * 4
            + MAX_INSTANCES * size_of::<Packed>()
            + size_of::<Fittings>()) as u64;
        let texture_bytes =
            caption_gpu_bytes();
        let retained = self.bus_service.as_ref().map_or(0, |b| b.frame.status.buffer_bytes + b.frame.status.texture_bytes);
        let upload = (vertices.len() * 52).max(indices.len() * 4).max(512 * 64 * 4) as u64;
        ensure!(
            retained + buffer_bytes + texture_bytes + upload <= GPU_LIMIT,
            "bus family actual measured GPU budget"
        );
        let source_shader = crate::road_pose::bus(shader()?,mode)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = crate::buffer_upload::create(
            &self.device,
            "actual complete2-kind Source bus geometry",
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        )?;
        let indices = crate::buffer_upload::create(
            &self.device,
            "actual Source bus indices",
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        )?;
        let poses=crate::road_pose::Bank::new(&self.device,"actual complete Source bus poses",(MAX_INSTANCES*POSE_BYTES)as u64,mode)?;
        let fitted = crate::buffer_upload::create(
            &self.device,
            "Source bus board/driver anchors",
            bytemuck::bytes_of(&fittings),
            wgpu::BufferUsages::UNIFORM,
        )?;
        let labels = texture(self, 512, 64, RESIDENT_SETS * 2);
        let roofs = texture(self, 256, 128, RESIDENT_SETS);
        let rears=texture(self,176,64,RESIDENT_SETS);
        let rear=rears.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()});
        let lv = labels.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let rv = roofs.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source bus caption sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("shared bus poses/captions/fittings"),
                entries: &[
                    mode.entry(0,(MAX_INSTANCES*POSE_BYTES)as u64),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5, visibility:wgpu::ShaderStages::FRAGMENT,
                        ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},
                        count:None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(size_of::<Fittings>() as u64),
                        },
                        count: None,
                    },
                ],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained bus shared binding"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&lv),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&rv),
                },wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::TextureView(&rear),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: fitted.as_entire_binding(),
                },
            ],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("bus atmosphere")?
            .layout;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("coherent Source bus pipeline layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&environment.layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("Source bus body/doors/captions"),
                source: wgpu::ShaderSource::Wgsl(source_shader.into()),
            });
        use crate::antialiasing::street_variants;
        let body_depth = std::sync::OnceLock::new();
        let ([opaque, glass], workers) = street_variants::prepare(
            self,
            |slot| pipeline(self, &module, &pipeline_layout, scene.sample_count(), slot == 1, &body_depth),
            street_variants::pop,
        );
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        crate::gpu_ready::wait(&self.device,&self.queue,submit,&self.device_loss,&self.lighting_owner,std::time::Duration::from_secs(30),"complete Source bus GPU acknowledgement").await?;
        for errors in workers {
            errors.await?;
        }
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("bus GPU preparation: {e}")
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mut frame = Frame::new();
        frame.status.buffer_bytes = buffer_bytes-poses.texture_bytes();
        frame.status.texture_bytes = texture_bytes+poses.texture_bytes();
        Ok(ReadyBuses {
            environment:environment.token.clone(),
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            _fittings: fitted,
            bind,
            labels,
            roofs,
            rears,
            opaque,
            glass,
            ranges,
            slots: [None; RESIDENT_SETS],
            frame,
        })
    }
    pub fn install_buses(&mut self, ready: ReadyBuses, source: &PreparedBuses) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "bus GPU asset owner");
        self.bus_service = Some(ready);
        Ok(())
    }
    pub fn buses_ready(&self, source: &PreparedBuses) -> bool {
        self.bus_service
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok() && source.owns(&b.asset))
    }
    pub fn bus_caption_ready(&self, source: &PreparedBuses, slot: usize, route: usize) -> bool {
        self.buses_ready(source)
            && self
                .bus_service
                .as_ref()
                .is_some_and(|b| b.slots.get(slot) == Some(&Some(route)))
    }
    pub fn update_buses(&mut self, source: &PreparedBuses, input: &[Instance]) -> Result<()> {
        self.update_buses_cockpit(source,input,None)
    }
    pub fn update_buses_cockpit(&mut self, source: &PreparedBuses, input: &[Instance],cockpit:Option<u64>) -> Result<()> {
        ensure!(
            self.buses_ready(source),
            "bus retained GPU family unavailable"
        );
        let b = self.bus_service.as_mut().unwrap();
        if b.frame.prepare(source, &b.slots, input,cockpit)? && !b.frame.rows.is_empty() {
            b.poses.write(&self.queue,bytemuck::cast_slice(&b.frame.rows));
        }
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Bus, input.iter().filter(|i| i.surface < 2).map(|i| {
            let bounds = source.metadata.bodies[i.kind as usize].pages[i.surface as usize].bounds;
            crate::dlss_nr::Actor::new(i.id, 0, i.model.map(|p| p.map(|x| x as f32)), bounds.map(|p| p.map(|x| x as f32)))
        }));
        Ok(())
    }
    /// A slot can be replaced only after the actual retained cohort stops using
    /// it. Pending captions never repaint a still-published old bus.
    pub fn upload_bus_caption(
        &mut self,
        source: &PreparedBuses,
        slot: usize,
        set: &CaptionSet,
    ) -> Result<()> {
        ensure!(
            self.buses_ready(source) && source.owns_set(set) && slot < RESIDENT_SETS,
            "bus caption actual GPU/asset/slot owner"
        );
        let b = self.bus_service.as_mut().unwrap();
        ensure!(
            !b.frame.input.iter().any(|i| i.slot == Some(slot as u32))
                || b.slots[slot] == Some(set.route),
            "bus caption slot still published by prior owner"
        );
        let filter = crate::srgb_mip::Filter::new();
        for (n, image) in set.images.iter().enumerate() {
            let mut pixels = std::borrow::Cow::Borrowed(image.pixels.as_slice());
            let (mut w, mut h) = (image.width, image.height);
            let mips = w.max(h).ilog2() + 1;
            for mip in 0..mips {
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: match n {2=>&b.roofs,3=>&b.rears,_=>&b.labels},
                        mip_level: mip,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: if n >= 2 {
                                slot as u32
                            } else {
                                slot as u32 * 2 + n as u32
                            },
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                if mip + 1 < mips {
                    pixels = std::borrow::Cow::Owned(filter.downsample(&pixels, w, h));
                    w = (w / 2).max(1);
                    h = (h / 2).max(1);
                }
            }
        }
        b.slots[slot] = Some(set.route);
        b.frame.status.resident_caption_sets = b.slots.iter().flatten().count();
        Ok(())
    }
    pub fn clear_buses(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Bus, []);
        if let Some(b) = &mut self.bus_service {
            b.frame.input.clear();
            b.frame.rows.clear();
            b.frame.ranges = std::array::from_fn(|_| 0..0);
            b.frame.status.instances = 0;
            b.frame.status.actors = 0;
            b.frame.status.cockpit = None;
        }
    }
    /// Last successfully published body input for this exact City ID.
    pub fn bus_draw_dents(&self, id: u64) -> Option<crate::city_cars::near::dents::Dents> {
        self.bus_service.as_ref()?.frame.input.iter()
            .find(|row| row.id == id && row.surface < 2).map(|row| row.dents)
    }
    /// Readonly: the last successfully published body row's model for this
    /// exact City ID (what is drawn), for Source CarPool.matrixOf consumers.
    pub fn bus_body_model(&self, id: u64) -> Option<[[f64; 4]; 4]> {
        let b = self.bus_service.as_ref().filter(|b| b.check(self).is_ok())?;
        b.frame.input.iter().find(|row| row.id == id && row.surface < 2).map(|row| row.model)
    }
    pub fn buses_status(&self) -> Option<Status> {
        self.bus_service
            .as_ref()
            .filter(|b| b.check(self).is_ok())
            .map(|b| b.frame.status)
    }
    pub(crate) fn check_buses_source(&self) -> Result<()> {
        if let Some(b) = &self.bus_service {
            b.check(self)?;
        }
        Ok(())
    }
    pub fn retained_bus_buffer_bytes(&self) -> u64 {
        self.bus_service
            .as_ref()
            .map_or(0, |b| b.frame.status.buffer_bytes)
    }
    pub fn retained_bus_pose_texture_bytes(&self)->u64{self.bus_service.as_ref().map_or(0,|s|s.poses.texture_bytes())}
    pub fn retained_bus_texture_bytes(&self) -> u64 {
        self.bus_service
            .as_ref()
            .map_or(0, |b| b.frame.status.texture_bytes)
    }
    pub fn retained_bus_cpu_bytes(&self) -> usize {
        self.bus_service.as_ref().map_or(0, |b| {
            size_of::<ReadyBuses>()
                + b.frame.rows.capacity() * size_of::<Packed>()
                + b.frame.input.capacity() * size_of::<Instance>()
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires a Windows DX12 GPU and FXC"]
    fn dx12_bus_variants_share_only_the_shadow_within_one_preparation() {
        use crate::antialiasing::street_variants;
        use crate::test_device::{dx12, ready};
        let r = dx12();
        let validation = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
        // Exercise the actual bus pass descriptors and compiler lanes in
        // isolation from the transport assets and the full lighting layout.
        let module = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(r#"
                @vertex fn vs_bus(@location(0) p:vec3<f32>)->@builtin(position) vec4<f32>{
                    return vec4(p,1.);
                }
                @fragment fn fs_bus()->@location(0) vec4<f32>{return vec4(1.);}
            "#.into()),
        });
        let layout = r.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None, bind_group_layouts: &[], immediate_size: 0,
        });
        let mut previous = None;
        for samples in [1, 4] {
            let slot = std::sync::OnceLock::new();
            let ([body, glass], checks) = street_variants::prepare(
                &r, |i| super::pipeline(&r, &module, &layout, samples, i == 1, &slot),
                street_variants::pop,
            );
            for check in checks { ready(check).unwrap(); }
            assert_ne!(*body, *glass);
            assert_eq!(body.aa().samples(), samples);
            assert_eq!(glass.aa().samples(), samples);
            assert_eq!(body.depth_ref(), glass.depth_ref());
            assert_ne!(previous.as_ref(), Some(body.depth_ref()));
            previous = Some(body.depth_ref().clone());
        }
        assert!(ready(validation.pop()).is_none());
    }
    #[test]
    fn lamp_depth_keeps_both_bus_bodies_and_driver_but_neither_glass_nor_boards() {
        use crate::sun_shadows::VehicleShadow::{Sun,Lamp};
        assert_eq!(super::shadow_draws(Lamp).collect::<Vec<_>>(), [0,1,3,4,6]);
        assert_eq!(super::shadow_draws(Sun).collect::<Vec<_>>(), [0,1,2,3,4,5,6]);
        assert_eq!(Lamp.materials(), 0..1);
        assert_eq!(Sun.materials(), 0..2);
    }

    #[test]
    fn restored_source_bus_picture_keeps_empty_line_roles_and_actual_pose(){
        use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},vehicle::{FourWheelClass,profile}};
        let budget=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&budget,1).unwrap();let lease=ids.allocate().unwrap();
        for class in [FourWheelClass::Bus,FourWheelClass::Minibus]{
            let car=sop_core::driving::Car::from_profile(profile(class,None).unwrap(),1.,2.,0.).unwrap();
            let pose=sop_core::presentation::Transform{origin:[1.,2.,3.],axes:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]};
            let camera=sop_core::Camera{eye:[1.,5.,-2.],target:[1.,3.,-2.],up:[0.,0.,1.],fov:60.,near:0.1};
            let make=|detail,cockpit,driver|super::restored_picture(super::RestoredInput{id:lease.id(),car:&car,pose,controlled:true,driver,camera,detail,reach:30.,night:true,cockpit}).unwrap();
            let street=make(true,None,false);let body=street[0].unwrap();
            assert_eq!(body.model,pose.render_matrix_f64().to_cols_array_2d());assert_eq!(body.id,lease.id().encoded());
            assert_eq!(body.kind,usize::from(class==FourWheelClass::Minibus)as u32);assert_eq!(body.surface,1);assert_eq!(street[1].unwrap().surface,2);assert!(street[2].is_none());
            assert!(street.iter().flatten().all(|p|p.slot.is_none()&&p.route==0));assert_eq!(body.lamps&16,16);
            let far=make(false,None,false);assert_eq!(far[0].unwrap().surface,0);assert!(far[1..].iter().all(Option::is_none));
            let native_cab=make(true,Some(lease.id()),false);assert!(native_cab[1..].iter().all(Option::is_none));
            assert_eq!(make(true,None,true)[2].unwrap().surface,3);
        }
    }
    #[test]
    fn coherent_bus_shader_and_measured_caption_arrays() {
        let s = super::shader().unwrap();
        let m = wgpu::naga::front::wgsl::parse_str(&s)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        assert_eq!(
            super::caption_gpu_bytes(),
            37401088
        );
    }
}
