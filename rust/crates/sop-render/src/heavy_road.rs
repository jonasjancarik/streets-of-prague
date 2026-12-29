//! One bounded Source commercial-body kit, shared by actual Traffic/loose/owned IDs.
crate::antialiasing::visit::fields!(ReadyHeavyRoad; amber_led, opaque, glass; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    city_cars::near::dents::Dents,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{ModelIdentity, heavy_road::PreparedHeavyRoad};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
pub const POSE_BYTES:usize=384;
pub const ENVIRONMENT_CPU_BYTES:usize=2*size_of::<Arc<()>>();
pub const MAX_INSTANCES: usize = 1024 * 3;
pub const GPU_BYTES: u64 = 16 * 1024 * 1024;
pub const PREPARATION_CPU_BYTES: usize = 64 * 1024 * 1024;
const DRAWS: usize = 10;
const AMBER_FACES:usize=64;
#[repr(C)]
#[derive(Clone,Copy,Default,PartialEq,bytemuck::Pod,bytemuck::Zeroable)]
struct Amber{pose:u32,bar:u32,on:u32,pad:u32}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub id: u64,
    pub kind: u32,
    pub surface: u32,
    pub lamps: u32,
    pub wet: f32,
    pub paint: [f32; 4],
    pub model: [[f64; 4]; 4],
    pub doors: [f32; 4],
    pub dents: Dents,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    paint: [f32; 4],
    doors: [f32; 4],
    control: [f32; 4],
    driver_dent: [f32; 4],
    blows: Dents,
}
const _: () = assert!(size_of::<Packed>() == POSE_BYTES);
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Fittings {
    drivers: [[[f32; 4]; 4]; 3],
}
struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub instances: usize,
    pub sequence: u64,
    pub buffer_bytes: u64,
    pub cockpit: Option<u64>,
    pub amber_faces:usize,
}
struct Frame {
    rows: Vec<Packed>,
    input: Vec<Instance>,
    keys: Vec<(u64, u32)>,
    ranges: [Range<u32>; DRAWS],
    status: Status,
    amber:[Amber;AMBER_FACES],
}
impl Frame {
    fn new() -> Self {
        Self {
            rows: Vec::with_capacity(MAX_INSTANCES),
            input: Vec::with_capacity(MAX_INSTANCES),
            keys: Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| 0..0),
            status: Default::default(),
            amber:[Amber::default();AMBER_FACES],
        }
    }
    fn update(
        &mut self,
        source: &PreparedHeavyRoad,
        input: &[Instance],
        cockpit: Option<u64>,
    ) -> Result<bool> {
        ensure!(
            input.len() <= MAX_INSTANCES && self.status.sequence < u64::MAX,
            "heavy frame capacity"
        );
        if self.input == input && self.status.cockpit == cockpit {
            return Ok(false);
        }
        self.keys.clear();
        for i in input {
            ensure!(
                i.kind < 3
                    && i.lamps<crate::car_environment::frame::PACKED_LIMIT
                    && i.surface < 4
                    && i.model
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && (*v as f32).is_finite())
                    && i.paint.iter().all(|v| v.is_finite() && *v >= 0.)
                    && i.doors.iter().all(|v| v.is_finite())
                    && i.wet.is_finite()
                    && (0. ..=1.).contains(&i.wet),
                "finite heavy body input"
            );
            i.dents.validate()?;
            if i.surface == 3 {
                let s = source.metadata.bodies[i.kind as usize].pages[1]
                    .driver_seat
                    .context("actual heavy donor seat")?;
                i.dents.seat(s[0], s[1], s[2], s[3])?;
            }
            self.keys.push((i.id, i.surface));
        }
        self.keys.sort_unstable();
        ensure!(
            !self.keys.windows(2).any(|p| p[0] == p[1]),
            "duplicate heavy draw owner/surface"
        );
        self.rows.clear();
        for d in 0..DRAWS {
            let start = self.rows.len() as u32;
            for i in input.iter().filter(|i| {
                if i.surface == 3 {
                    d == 9
                } else {
                    d == i.kind as usize * 3 + i.surface as usize
                }
            }) {
                let driver = if i.surface == 3 {
                    let s = source.metadata.bodies[i.kind as usize].pages[1]
                        .driver_seat
                        .unwrap();
                    let [inward, keep] = i
                        .dents
                        .seat(s[0], s[1], s[2], s[3])
                        .expect("validated donor fit");
                    [inward as f32, keep as f32, 0., 0.]
                } else {
                    [0., 1., 0., 0.]
                };
                self.rows.push(Packed {
                    model: i.model.map(|c| c.map(|v| v as f32)),
                    paint: i.paint,
                    doors: i.doors,
                    control: [i.kind as f32, i.surface as f32, i.wet, i.lamps as f32],
                    driver_dent: driver,
                    blows: i.dents,
                });
            }
            self.ranges[d] = start..self.rows.len() as u32;
        }
        self.input.clear();
        self.input.extend_from_slice(input);
        self.status.instances = input.len();
        self.status.cockpit = cockpit;
        self.status.sequence += 1;
        Ok(true)
    }
}
pub struct ReadyHeavyRoad {
    environment:Arc<()>,
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    meshes: Vec<Mesh>,
    poses: wgpu::Buffer,
    _fittings: wgpu::Buffer,
    amber:wgpu::Buffer,
    amber_led:crate::antialiasing::Pipeline,
    bind: wgpu::BindGroup,
    opaque: crate::sun_shadows::Pipeline,
    glass: crate::sun_shadows::Pipeline,
    geometry: [Range<u32>; DRAWS],
    frame: Frame,
}
impl ReadyHeavyRoad {
    pub(crate) fn cockpit_id(&self) -> Option<u64> {
        self.frame.status.cockpit
    }
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(Arc::ptr_eq(&self.environment,&r.car_environment()?.token),"heavy car environment owner replaced");
        let s = r.source_scene.as_ref().context("heavy Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, s.city_token())
                && self.samples == s.sample_count(),
            "heavy GPU/scene owner"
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
        self.draw_inner(p, environment, Some(shared), stats, None)
    }
    pub(crate) fn draw_vehicle_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
        pass: crate::sun_shadows::VehicleShadow,
    ) {
        self.draw_inner(p, environment, None, stats, Some(pass))
    }
    fn draw_inner<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        shared: Option<&'a wgpu::BindGroup>,
        stats: &mut DrawStats,
        shadow: Option<crate::sun_shadows::VehicleShadow>,
    ) {
        if self.frame.rows.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        if let Some(s) = shared {
            p.set_bind_group(3, s, &[]);
        }
        for glass in [false, true] {
            if glass && shadow == Some(crate::sun_shadows::VehicleShadow::Lamp) { continue; }
            for d in 0..DRAWS {
                if self.frame.ranges[d].is_empty() || (d < 9 && d % 3 == 2) != glass {
                    continue;
                }
                let mesh = if d == 9 {
                    6
                } else {
                    d / 3 * 2 + usize::from(d % 3 != 0)
                };
                let m = &self.meshes[mesh];
                p.set_vertex_buffer(0, m.vertices.slice(..));
                p.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                let pipeline = if glass { &self.glass } else { &self.opaque };
                p.set_pipeline(if shared.is_some() {
                    pipeline
                } else {
                    crate::sun_shadows::Pipeline::depth_ref(pipeline)
                });
                p.draw_indexed(self.geometry[d].clone(), 0, self.frame.ranges[d].clone());
                stats.actor_draws += 1;
                stats.triangles += u64::from(self.geometry[d].end - self.geometry[d].start)
                    * u64::from(self.frame.ranges[d].end - self.frame.ranges[d].start)
                    / 3;
            }
        }
        if shared.is_some()&&self.frame.status.amber_faces!=0{
            p.set_pipeline(&self.amber_led);p.draw(0..36,0..self.frame.status.amber_faces as u32);
            stats.actor_draws+=1;stats.triangles+=12*self.frame.status.amber_faces as u64;
        }
    }
}
pub fn frame_cpu_bytes() -> usize {
    size_of::<ReadyHeavyRoad>()
        + 7 * size_of::<Mesh>()
        + MAX_INSTANCES * (size_of::<Packed>() + size_of::<Instance>() + size_of::<(u64, u32)>())
}
pub fn shader() -> Result<String> {
    let s = source_shaders::vehicle_atmosphere()?;
    let at = s
        .find("@vertex fn vs_main")
        .context("heavy Source shader seam")?;
    Ok(format!(
        "{}\n{}\n{}\n{}\n{}",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        crate::city_cars::near::dents::WGSL
            .replace(
                "@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;",
                ""
            )
            .replace(
                "dents_bank[instance].rows",
                "heavy_poses[instance].blows.rows"
            ),
        format_args!("{}\n{}",include_str!("heavy_road.wgsl"),include_str!("refuse_beacons.wgsl")),
        crate::car_environment::frame::wgsl(),crate::source_wear::WGSL
    ))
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
    crate::sun_shadows::Pipeline::vehicle(
        &r.device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("Source shared procedural heavy road"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_heavy"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 52,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_heavy"),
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
fn amber_pipeline(r:&Renderer,module:&wgpu::ShaderModule,layout:&wgpu::PipelineLayout,samples:u32)->crate::antialiasing::Pipeline{
    crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor{label:Some("Source Garbage four amber LEDs; no corona"),layout:Some(layout),vertex:wgpu::VertexState{module,entry_point:Some("vs_refuse_led"),compilation_options:Default::default(),buffers:&[]},fragment:Some(wgpu::FragmentState{module,entry_point:Some("fs_refuse_led"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:SCENE_FORMAT,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),primitive:wgpu::PrimitiveState{cull_mode:Some(wgpu::Face::Back),..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(true),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:None})
}
impl Renderer {
    pub async fn prepare_heavy_roads(&self, source: &PreparedHeavyRoad) -> Result<ReadyHeavyRoad> {
        let environment=self.car_environment()?;
        let limits=self.device.limits();
        ensure!(limits.max_inter_stage_shader_variables>=12&&limits.max_sampled_textures_per_shader_stage>=13&&limits.max_samplers_per_shader_stage>=6,"heavy shared environment adapter limits");
        let scene = self.source_scene.as_ref().context("heavy Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "heavy Source profile"
        );
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("heavy atmosphere")?
            .layout;
        let source_shader = shader()?;
        let geometry_bytes = source
            .metadata
            .bodies
            .iter()
            .flat_map(|b| &b.pages)
            .map(|p| source.vertices(p).len() + source.indices(p).len())
            .sum::<usize>()
            + source.driver_vertices().len()
            + source.driver_indices().len();
        let buffer_bytes =
            (geometry_bytes + MAX_INSTANCES * size_of::<Packed>() + size_of::<Fittings>()+AMBER_FACES*size_of::<Amber>()) as u64;
        let upload = source
            .metadata
            .bodies
            .iter()
            .flat_map(|b| &b.pages)
            .map(|p| source.vertices(p).len().max(source.indices(p).len()))
            .chain([
                source.driver_vertices().len(),
                source.driver_indices().len(),
            ])
            .max()
            .unwrap() as u64;
        let retained = self
            .heavy_road
            .as_ref()
            .map_or(0, |p| p.frame.status.buffer_bytes);
        ensure!(
            retained + buffer_bytes + upload <= GPU_BYTES
                && (MAX_INSTANCES * size_of::<Packed>()) as u64
                    <= self.device.limits().max_storage_buffer_binding_size,
            "heavy complete current/cold/upload GPU invoice"
        );
        let fittings = Fittings {
            drivers: std::array::from_fn(|n| {
                let s = source.metadata.bodies[n].pages[1].driver_seat.unwrap();
                let scale = 1.01_f64.min((s[3] - 0.115 - s[1]) / source.metadata.driver.height);
                glam::Mat4::from_scale_rotation_translation(
                    glam::Vec3::splat(scale as f32),
                    glam::Quat::IDENTITY,
                    glam::Vec3::new(s[0] as f32, s[1] as f32, s[2] as f32),
                )
                .to_cols_array_2d()
            }),
        };
        let mut geometry: [Range<u32>; DRAWS] = std::array::from_fn(|_| 0..0);
        for (n, b) in source.metadata.bodies.iter().enumerate() {
            geometry[n * 3] = 0..b.pages[0].indices as u32;
            for g in &b.pages[1].groups {
                geometry[n * 3 + 1 + g.material] = g.start as u32..(g.start + g.count) as u32;
            }
        }
        geometry[9] = 0..source.metadata.driver.indices as u32;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut meshes = Vec::with_capacity(7);
        for b in &source.metadata.bodies {
            for p in &b.pages {
                meshes.push(Mesh {
                    vertices: self
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Source heavy page"),
                            contents: source.vertices(p),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                    indices: self
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Source heavy indices"),
                            contents: source.indices(p),
                            usage: wgpu::BufferUsages::INDEX,
                        }),
                });
            }
        }
        meshes.push(Mesh {
            vertices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Source heavy seated driver"),
                    contents: source.driver_vertices(),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            indices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Source heavy seated driver indices"),
                    contents: source.driver_indices(),
                    usage: wgpu::BufferUsages::INDEX,
                }),
        });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("heavy bounded shared poses"),
            size: (MAX_INSTANCES * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fitted = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("heavy actual driver fittings"),
                contents: bytemuck::bytes_of(&fittings),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let amber=self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("same heavy Source amber face rows"),size:(AMBER_FACES*size_of::<Amber>())as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("heavy shared family"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                (MAX_INSTANCES * size_of::<Packed>()) as u64,
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(size_of::<Fittings>() as u64),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only:true},has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new((AMBER_FACES*size_of::<Amber>())as u64)},count:None},
                ],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("heavy shared poses/fittings"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: fitted.as_entire_binding(),
                },
                wgpu::BindGroupEntry{binding:2,resource:amber.as_entire_binding()},
            ],
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("coherent Source heavy pipeline"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&environment.layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("Source heavy bodies/doors/dents/cab"),
                source: wgpu::ShaderSource::Wgsl(source_shader.into()),
            });
        use crate::antialiasing::street_variants;
        enum Pass {
            Body(crate::sun_shadows::Pipeline),
            Beacon(crate::antialiasing::Pipeline),
        }
        let body_depth = std::sync::OnceLock::new();
        let (passes, workers) = street_variants::prepare_blends(
            self,
            2,
            |slot| if slot == 2 {
                Pass::Beacon(amber_pipeline(self, &module, &pipeline_layout, scene.sample_count()))
            } else {
                Pass::Body(pipeline(self, &module, &pipeline_layout, scene.sample_count(), slot == 1, &body_depth))
            },
            street_variants::pop,
        );
        let [Pass::Body(opaque), Pass::Body(glass), Pass::Beacon(amber_led)] = passes
            else { unreachable!("fixed heavy road pipeline slots") };
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        for errors in workers {
            errors.await?;
        }
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("heavy GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mut frame = Frame::new();
        frame.status.buffer_bytes = buffer_bytes;
        Ok(ReadyHeavyRoad {
            environment:environment.token.clone(),
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            meshes,
            poses,
            _fittings: fitted,
            amber,amber_led,
            bind,
            opaque,
            glass,
            geometry,
            frame,
        })
    }
    pub fn heavy_roads_ready(&self, source: &PreparedHeavyRoad) -> bool {
        self.heavy_road
            .as_ref()
            .is_some_and(|p| source.owns(&p.asset) && p.check(self).is_ok())
    }
    pub fn install_heavy_roads(
        &mut self,
        ready: ReadyHeavyRoad,
        source: &PreparedHeavyRoad,
    ) -> Result<()> {
        ensure!(source.owns(&ready.asset), "heavy immutable model owner");
        ready.check(self)?;
        self.heavy_road = Some(ready);
        Ok(())
    }
    pub fn update_heavy_roads(
        &mut self,
        source: &PreparedHeavyRoad,
        input: &[Instance],
        cockpit: Option<u64>,
    ) -> Result<()> {
        ensure!(self.heavy_roads_ready(source), "heavy GPU model owner");
        let p = self.heavy_road.as_mut().unwrap();
        let changed = p.frame.update(source, input, cockpit)?;
        if changed && !p.frame.rows.is_empty() {
            self.queue
                .write_buffer(&p.poses, 0, bytemuck::cast_slice(&p.frame.rows));
        }
        p.frame.status.amber_faces=0;
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Heavy, input.iter().filter(|i| i.surface < 2).map(|i| {
            let bounds = source.metadata.bodies[i.kind as usize].pages[i.surface as usize].bounds;
            crate::dlss_nr::Actor::from_world(i.id, 0, i.model, bounds)
        }));
        Ok(())
    }
    /// Source global beacon priority is Police -> Fire -> Medical -> Refuse.
    /// A face row references the existing actual heavy pose; no second model.
    pub fn update_refuse_beacons(&mut self,time:f64,ids:impl IntoIterator<Item=u64>)->Result<()>{
        ensure!(time.is_finite()&&time>=0.,"actual Refuse shared beacon clock");
        let used=self.police_beacon_faces()+self.fire_beacon_faces()+self.medical_beacon_faces();
        let limit=AMBER_FACES.saturating_sub(used.min(AMBER_FACES));
        let Some(p)=&mut self.heavy_road else{return Ok(());};
        let [left,right]=crate::street_lamps::ServiceBar::Refuse.flash(time).map(|v|v as u32);
        let mut next=[Amber::default();AMBER_FACES];let mut count=0;
        'actors:for id in ids {
            let pose=(6..9).find_map(|d|p.frame.input.iter().filter(|i|i.kind==2&&i.surface==(d%3)as u32).position(|i|i.id==id).map(|offset|p.frame.ranges[d].start+offset as u32));
            let Some(pose)=pose else{continue;};
            for bar in 0..4{if count==limit{break 'actors;}let on=if bar%2==1{left}else{right};next[count]=Amber{pose,bar,on,pad:0};count+=1;}
        }
        if count!=p.frame.status.amber_faces||p.frame.amber[..count]!=next[..count]{
            p.frame.amber=next;if count!=0{self.queue.write_buffer(&p.amber,0,bytemuck::cast_slice(&p.frame.amber[..count]));}
        }
        p.frame.status.amber_faces=count;Ok(())
    }
    pub fn clear_heavy_roads(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Heavy, []);
        if let Some(p) = &mut self.heavy_road {
            p.frame.input.clear();
            p.frame.rows.clear();
            p.frame.status.instances = 0;
            p.frame.status.cockpit = None;
            p.frame.status.amber_faces=0;
            p.frame.ranges = std::array::from_fn(|_| 0..0);
        }
    }
    pub(crate) fn check_heavy_road_source(&self) -> Result<()> {
        if let Some(p) = &self.heavy_road {
            p.check(self)?;
        }
        Ok(())
    }
    pub fn heavy_road_status(&self) -> Option<Status> {
        self.heavy_road.as_ref().map(|p| p.frame.status)
    }
    /// Readonly: the published body row's model for this exact City ID (what
    /// is drawn), for Source CarPool.matrixOf consumers.
    pub fn heavy_road_body_model(&self, id: u64) -> Option<[[f64; 4]; 4]> {
        let p = self.heavy_road.as_ref().filter(|p| p.check(self).is_ok())?;
        p.frame.input.iter().find(|row| row.id == id && row.surface < 2).map(|row| row.model)
    }
    pub fn heavy_road_draw_dents(&self, id: u64) -> Option<Dents> {
        self.heavy_road
            .as_ref()?
            .frame
            .input
            .iter()
            .find(|p| p.id == id && p.surface < 2)
            .map(|p| p.dents)
    }
    pub fn retained_heavy_road_buffer_bytes(&self) -> u64 {
        self.heavy_road
            .as_ref()
            .map_or(0, |p| p.frame.status.buffer_bytes)
    }
    pub fn retained_heavy_road_cpu_bytes(&self) -> usize {
        self.heavy_road.as_ref().map_or(0, |p| {
            size_of::<ReadyHeavyRoad>()
                + p.meshes.capacity() * size_of::<Mesh>()
                + p.frame.rows.capacity() * size_of::<Packed>()
                + p.frame.input.capacity() * size_of::<Instance>()
                + p.frame.keys.capacity() * size_of::<(u64, u32)>()
        })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn complete_heavy_body_shadow_shader_is_coherent() {
        let s = super::shader().unwrap();
        let m = wgpu::naga::front::wgsl::parse_str(&s)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
    }
}
