//! Actual helicopter GLB/cockpit/material pages. Core retains flight authority.
crate::antialiasing::visit::fields!(Ready; pipelines, effects; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    police_air::{PreparedPoliceAir, Vertex},
};
use std::{mem::size_of, ops::Range, sync::Arc};
#[path = "police_air_fx.rs"]
mod fx;
pub use fx::{Spot, shader as effect_shader};
#[path = "police_air/pose_room.rs"]
mod pose_room;
pub use pose_room::{AirPoseRoomBytes, AirPoseRoomRequest, ReadyAirPoseRoom};

#[derive(Clone, Copy)]
pub struct Instance {
    /// Full semantic Source epoch/serial, in the aircraft namespace.
    pub key: u64,
    pub state: sop_core::police::air::Snapshot,
    pub street: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Domain {
    Police,
    Player,
}
/// No high-bit partition: both complete epoch/serial words survive in each
/// independent aircraft domain, even when those words happen to be equal.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    domain: Domain,
    epoch: u32,
    serial: u32,
}
impl Key {
    fn police(key: u64) -> Self {
        Self {
            domain: Domain::Police,
            epoch: (key >> 32) as u32,
            serial: key as u32,
        }
    }
    pub fn player(key: sop_core::helicopter::Key) -> Self {
        Self {
            domain: Domain::Player,
            epoch: key.epoch(),
            serial: key.serial(),
        }
    }
}
#[derive(Clone, Copy)]
pub struct Pose {
    pub point: [f64; 2],
    pub z: f64,
    pub heading: f64,
    pub blades: f64,
    pub fan: f64,
    pub pitch: f64,
    pub roll: f64,
    pub spin: f64,
    pub wrecked: bool,
    gone: bool,
}
impl Pose {
    pub fn player(h: sop_core::helicopter::Snapshot) -> Self {
        Self {
            point: h.point,
            z: h.z,
            heading: h.heading,
            blades: h.blades,
            fan: h.fan,
            pitch: h.pitch,
            roll: h.roll,
            spin: h.spin,
            wrecked: h.wrecked,
            gone: false,
        }
    }
    fn police(h: sop_core::police::air::Snapshot) -> Self {
        Self {
            point: h.point,
            z: h.z,
            heading: h.heading,
            blades: h.blades,
            fan: h.fan,
            pitch: h.pitch,
            roll: h.roll,
            spin: 1.,
            wrecked: false,
            gone: h.gone,
        }
    }
}
#[derive(Clone, Copy)]
pub struct AircraftInstance {
    pub key: Key,
    pub pose: Pose,
    pub street: bool,
}
impl From<Instance> for AircraftInstance {
    fn from(i: Instance) -> Self {
        Self {
            key: Key::police(i.key),
            pose: Pose::police(i.state),
            street: i.street,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    wear: [f32; 4],
    material: [f32; 4],
    specular: [f32; 4],
    paint: [f32; 4],
}
#[derive(Clone, PartialEq)]
struct Draw {
    vertices: Range<u32>,
    row: u32,
    pipeline: usize,
    casts_shadow: bool,
}
// helicopter.ts sets castShadow on the actual body, glass and blades.
// The two rotor trails, blur disc and helicopterCabin.ts instruments
// remain visible in colour only, even when the rotor is at rest.
fn casts_shadow(page: &sop_world::models::police_air::Page, group: &sop_world::models::police_air::Group) -> bool {
    group.start < page.vertices.saturating_sub(page.cockpit_vertices)
        && !(group.transparent && (group.part == 1 || group.basic))
}
pub struct Ready {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    poses: crate::road_pose::Bank,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipelines: [crate::sun_shadows::Pipeline; 8],
    effects: fx::Effects,
    capacity: usize,
    rows: Vec<Packed>,
    draws: Vec<Draw>,
    ids: Vec<Key>,
    sequence: u64,
    bytes: u64,
}
#[derive(serde::Serialize)]
pub struct Status<'a> {
    pub keys: &'a [Key],
    pub capacity: usize,
    pub draws: usize,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
    pub sequence: u64,
}
pub fn shader() -> Result<String> {
    let source = source_shaders::atmosphere_shader(Family::World)?;
    let at = source
        .find("@vertex fn vs_main")
        .context("police air Source shader")?;
    let tram = include_str!("tram_service.wgsl");
    let noise = &tram[tram.find("// wear.ts").unwrap()..tram.find("@fragment fn fs_tram").unwrap()];
    Ok(format!(
        "{}\n{}\n{}",
        source[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        noise,
        include_str!("police_air.wgsl")
    ))
}
fn groups(source: &PreparedPoliceAir) -> usize {
    source
        .page(false)
        .groups
        .len()
        .max(source.page(true).groups.len())
}
pub fn gpu_bytes(source: &PreparedPoliceAir, capacity: usize) -> Result<u64> {
    ensure!(capacity > 0, "actual nonempty air draw allocation");
    let bytes = capacity
        .checked_mul(groups(source))
        .and_then(|n| n.checked_mul(size_of::<Packed>()))
        .and_then(|n| n.checked_add(std::mem::size_of_val(source.vertices())))
        .context("police air GPU invoice arithmetic")?;
    Ok((bytes + fx::gpu_bytes()) as u64)
}
pub fn coordinator_bytes(source: &PreparedPoliceAir, capacity: usize) -> Result<usize> {
    capacity
        .checked_mul(groups(source))
        .and_then(|n| n.checked_mul(size_of::<Packed>() + size_of::<Draw>()))
        .and_then(|n| {
            n.checked_add(capacity * size_of::<Key>() + size_of::<Ready>() + fx::cpu_bytes())
        })
        .context("police air CPU coordinator arithmetic")
}
impl Ready {
    pub(crate) fn queue_bytes(&self)->u64{self.poses.buffer_bytes()+self.poses.texture_bytes()+self.effects.queue_bytes()}
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r.source_scene.as_ref().context("police air Source scene")?;
        r.check_source_owner(scene)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "police air GPU owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, shared, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for transparent in [false, true] {
            for draw in &self.draws {
                if (draw.pipeline & 1 != 0) == transparent {
                    pass.set_pipeline(&self.pipelines[draw.pipeline]);
                    pass.draw(draw.vertices.clone(), draw.row..draw.row + 1);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(draw.vertices.end - draw.vertices.start) / 3;
                }
            }
        }
        self.effects.draw(pass, stats);
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for transparent in [false, true] {
            for draw in &self.draws {
                if draw.casts_shadow && (draw.pipeline & 1 != 0) == transparent {
                    pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(
                        &self.pipelines[draw.pipeline],
                    ));
                    pass.draw(draw.vertices.clone(), draw.row..draw.row + 1);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(draw.vertices.end - draw.vertices.start) / 3;
                }
            }
        }
    }
    pub fn status(&self) -> Status<'_> {
        Status {
            keys: &self.ids,
            capacity: self.capacity,
            draws: self.draws.len(),
            gpu_bytes: self.bytes,
            cpu_bytes: size_of::<Self>()
                + self.rows.capacity() * size_of::<Packed>()
                + self.draws.capacity() * size_of::<Draw>()
                + self.ids.capacity() * size_of::<Key>()
                + fx::cpu_bytes(),
            sequence: self.sequence,
        }
    }
}
impl Renderer {
    /// Host holds actual CPU coordinator and upload overlap under its cache
    /// before allocation. GPU resources retain the existing device/presentation
    /// admission; their independent byte invoice is not a cache GPU debit.
    pub async fn prepare_police_air(
        &self,
        source: &PreparedPoliceAir,
        capacity: usize,
    ) -> Result<Ready> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("police air actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "police air atmosphere profile"
        );
        let mode=crate::road_pose::Mode::for_renderer(self);
        let bytes = gpu_bytes_mode(source,capacity,mode)?;
        let row_count = capacity.checked_mul(groups(source)).context("actual aircraft row capacity")?;
        ensure!(
            if mode==crate::road_pose::Mode::Storage{(row_count*size_of::<Packed>())as u64<=self.device.limits().max_storage_buffer_binding_size}else{self.device.limits().max_sampled_textures_per_shader_stage>=16&&crate::road_pose::Bank::padded_bytes((row_count*size_of::<Packed>())as u64,mode)?/4096<=u64::from(self.device.limits().max_texture_dimension_2d)},
            "police air storage limit"
        );
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertices = crate::buffer_upload::create(
            &self.device,
            "actual helicopter GLB and Source cockpit",
            bytemuck::cast_slice(source.vertices()),
            wgpu::BufferUsages::VERTEX,
        )?;
        let poses=crate::road_pose::Bank::new_padded(&self.device,"Source helicopter material poses",(row_count*size_of::<Packed>())as u64,mode)?;
        let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label:Some("Source police air material poses"),
            entries:&[packet_entry(mode,(row_count*size_of::<Packed>())as u64)],
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source police air poses"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("police air empty"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("police air empty"),
            layout: &empty_layout,
            entries: &[],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("police air shared atmosphere")?
            .layout;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("authentic police air Source materials"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("actual police air Source shader"),
                source: wgpu::ShaderSource::Wgsl(crate::road_pose::air(shader()?,mode,false)?.into()),
            },self.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32,4=>Float32,5=>Float32];
        let (pipelines, workers) = crate::antialiasing::street_variants::prepare(self, |flags| {
            crate::sun_shadows::Pipeline::new(
                &self.device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Source helicopter material flags"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_air"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTR,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_air"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: if flags & 1 != 0 {
                                Some(wgpu::BlendState::ALPHA_BLENDING)
                            } else {
                                None
                            },
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if flags & 4 != 0 {
                            None
                        } else {
                            Some(wgpu::Face::Back)
                        },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(flags & 2 != 0),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: scene.sample_count(),
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                },
            )
        }, crate::antialiasing::street_variants::pop);
        let effects = fx::Effects::prepare(self, shared, scene.sample_count())?;
        // pop() removes the scope immediately, before its future is awaited.
        // OOM was pushed last; early Err/cancellation also drops these guards
        // in this reverse declaration order, with no await while they are live.
        let oom = oom.pop();
        let validation = validation.pop();
        self.wait_source_preparation().await?;
        for errors in workers { errors.await?; }
        if let Some(error) = validation.await.or(oom.await) {
            anyhow::bail!("police air GPU preparation: {error}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(Ready {
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            poses,
            bind,
            empty,
            pipelines,
            effects,
            capacity,
            rows: Vec::with_capacity(row_count),
            draws: Vec::with_capacity(row_count),
            ids: Vec::with_capacity(capacity),
            sequence: 0,
            bytes,
        })
    }
    pub fn install_police_air(&mut self, ready: Ready, source: &PreparedPoliceAir) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "police air install actual asset");
        self.police_air = Some(ready);
        Ok(())
    }
    pub fn police_air_ready(&self, source: &PreparedPoliceAir, capacity: usize) -> bool {
        self.police_air.as_ref().is_some_and(|p| {
            p.check(self).is_ok() && source.owns(&p.asset) && p.capacity >= capacity
        })
    }
    pub fn clear_police_air(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Aircraft, []);
        if let Some(ready) = &mut self.police_air {
            ready.rows.clear();
            ready.draws.clear();
            ready.ids.clear();
            ready.effects.clear();
        }
    }
    pub fn update_police_effects(
        &mut self,
        source: &PreparedPoliceAir,
        traces: &sop_core::police::Tracers,
        spot: Option<Spot>,
    ) -> Result<()> {
        ensure!(
            self.police_air_ready(source, 1),
            "police effects actual GPU owner"
        );
        self.police_air
            .as_mut()
            .unwrap()
            .effects
            .update(traces, if self.light_fx.is_some(){None}else{spot})?;
        if !self.stage_service_poses() {
            self.police_air.as_ref().unwrap().effects.write(&self.queue);
        }
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn flush_source_aircraft(&self) -> bool {
        let Some(ready) = &self.police_air else { return false };
        let effects = ready.effects.write(&self.queue);
        if ready.rows.is_empty() { return effects }
        ready.poses.write(&self.queue, bytemuck::cast_slice(&ready.rows));
        true
    }
    pub fn police_air_status(&self) -> Option<Status<'_>> {
        self.police_air.as_ref().map(Ready::status)
    }
    pub fn update_police_air(
        &mut self,
        source: &PreparedPoliceAir,
        input: &[Instance],
    ) -> Result<()> {
        self.update_aircraft_iter(source, input.iter().copied().map(AircraftInstance::from))
    }
    /// Borrow an existing owned Source entry list; no duplicate input Vec or
    /// aircraft/density cap is introduced for a browser host.
    pub fn update_police_air_iter(&mut self,source:&PreparedPoliceAir,input:impl ExactSizeIterator<Item=Instance>+Clone)->Result<()>{
        self.update_aircraft_iter(source,input.map(AircraftInstance::from))
    }
    /// One actual draw owner for police and player aircraft. The host combines
    /// already-owned packets before upload, so neither family clears the other.
    pub fn update_aircraft(
        &mut self,
        source: &PreparedPoliceAir,
        input: &[AircraftInstance],
    ) -> Result<()> {
        self.update_aircraft_iter(source, input.iter().copied())
    }
    fn update_aircraft_iter(
        &mut self,
        source: &PreparedPoliceAir,
        input: impl ExactSizeIterator<Item = AircraftInstance> + Clone,
    ) -> Result<()> {
        ensure!(
            self.police_air_ready(source, input.len()),
            "police air complete current owner/capacity"
        );
        let staged = self.stage_service_poses();
        let ready = self.police_air.as_mut().unwrap();
        for (n, instance) in input.clone().enumerate() {
            let h = instance.pose;
            ensure!(
                instance.key.epoch != 0
                    && instance.key.serial != 0
                    && !input.clone().take(n).any(|old| old.key == instance.key)
                    && !h.gone,
                "police air full identity"
            );
            ensure!(
                h.point
                    .into_iter()
                    .chain([h.z, h.heading, h.pitch, h.roll, h.blades, h.fan, h.spin])
                    .all(f64::is_finite)
                    && (0. ..=1.).contains(&h.spin),
                "police air finite current pose"
            );
        }
        ready.rows.clear();
        ready.draws.clear();
        ready.ids.clear();
        #[cfg(windows)]
        let nr_input = input.clone();
        for instance in input {
            let h = instance.pose;
            let page = source.page(instance.street && !h.wrecked);
            let body = body_transform(h);
            for group in &page.groups {
                let disc = group.part == 0 && group.transparent && group.basic;
                if h.wrecked && (group.part != 0 || disc) {
                    continue;
                }
                let (hub, rotation) = match group.part {
                    1 => (page.rotor_hub, glam::DMat4::from_rotation_y(h.blades)),
                    2 => (page.tail_hub, glam::DMat4::from_rotation_z(h.fan)),
                    _ => ([0.; 3], glam::DMat4::IDENTITY),
                };
                let hub = glam::DVec3::from_array(hub);
                let model = body
                    * glam::DMat4::from_translation(hub)
                    * rotation
                    * glam::DMat4::from_translation(-hub);
                let (wear, has, mottle) = group.wear.as_ref().map_or(([0.; 4], 0., 0.), |w| {
                    ([w.foot, w.grime, w.streaks, w.dust], 1., w.mottle)
                });
                let row = ready.rows.len() as u32;
                ready.rows.push(Packed {
                    model: model.as_mat4().to_cols_array_2d(),
                    normal: model.inverse().transpose().as_mat4().to_cols_array_2d(),
                    wear,
                    material: [
                        f32::from(group.basic),
                        has,
                        mottle,
                        if disc || group.part == 1 && group.transparent {
                            h.spin as f32
                        } else {
                            1.
                        },
                    ],
                    specular: [
                        group.specular[0],
                        group.specular[1],
                        group.specular[2],
                        if group.phong { group.shininess } else { 0. },
                    ],
                    paint: paint(
                        instance.key.domain,
                        h.wrecked,
                        group.painted,
                        group.transparent,
                    ),
                });
                let first = page.offset / size_of::<Vertex>() + group.start;
                ready.draws.push(Draw {
                    casts_shadow: casts_shadow(page, group),
                    vertices: first as u32..(first + group.vertices) as u32,
                    row,
                    pipeline: usize::from(group.transparent)
                        | (usize::from(group.depth_write) << 1)
                        | (usize::from(group.double_side) << 2),
                });
            }
            ready.ids.push(instance.key);
        }
        if !staged && !ready.rows.is_empty() {
            ready.poses.write(&self.queue,bytemuck::cast_slice(&ready.rows));
        }
        ready.sequence = ready
            .sequence
            .checked_add(1)
            .context("police air draw sequence")?;
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Aircraft, nr_input.map(|i| {
            let bounds = source.page(i.street && !i.pose.wrecked).bounds;
            let id = (u64::from(i.key.epoch) << 32) | u64::from(i.key.serial);
            crate::dlss_nr::Actor::from_world(id, i.key.domain as usize, body_transform(i.pose).to_cols_array_2d(), bounds)
        }));
        Ok(())
    }
}

fn body_transform(h: Pose) -> glam::DMat4 {
    glam::DMat4::from_translation(glam::DVec3::new(h.point[0], h.z, -h.point[1]))
        * glam::DMat4::from_quat(glam::DQuat::from_euler(
            glam::EulerRot::YZX, h.heading, h.pitch, h.roll,
        ))
}

fn paint(domain: Domain, wrecked: bool, painted: u8, transparent: bool) -> [f32; 4] {
    // Source's four immutable sRGB colours converted once to the draw bank's
    // linear f32 space. No per-frame colour decode/texture/model duplication.
    let colour = if wrecked && !transparent {
        Some([0.02121901, 0.01850022, 0.016807375]) // #282523
    } else if domain == Domain::Player {
        match painted {
            1 => Some([0.57758045, 0.030713445, 0.024157632]), // #c8312b
            2 => Some([0.8879231, 0.8631572, 0.80695224]), // #f2efe8
            3 => Some([0.023153367, 0.026241222, 0.030713445]), // #2a2d31
            _ => None,
        }
    } else {
        None
    };
    colour.map_or([0.; 4], |c| {
        [c[0], c[1], c[2], 1.]
    })
}


fn packet_entry(mode:crate::road_pose::Mode,bytes:u64)->wgpu::BindGroupLayoutEntry{
    let mut entry=mode.entry(0,bytes);entry.visibility=wgpu::ShaderStages::VERTEX|wgpu::ShaderStages::FRAGMENT;entry
}
fn gpu_bytes_mode(source:&PreparedPoliceAir,capacity:usize,mode:crate::road_pose::Mode)->Result<u64>{
    ensure!(capacity>0,"actual nonempty air draw allocation");
    let rows=capacity.checked_mul(groups(source)).and_then(|n|n.checked_mul(size_of::<Packed>())).context("actual aircraft pose bytes")?;
    crate::road_pose::Bank::padded_bytes(rows as u64,mode)?.checked_add(std::mem::size_of_val(source.vertices())as u64)
        .and_then(|b|b.checked_add(fx::gpu_bytes_mode(mode).ok()?)).context("actual aircraft GPU ownership invoice")
}
impl Renderer{
    pub fn police_air_gpu_bytes(&self,source:&PreparedPoliceAir,capacity:usize)->Result<u64>{gpu_bytes_mode(source,capacity,crate::road_pose::Mode::for_renderer(self))}
    pub fn police_air_queue_bytes(&self,source:&PreparedPoliceAir,capacity:usize)->Result<u64>{self.police_air_gpu_bytes(source,capacity)?.checked_sub(std::mem::size_of_val(source.vertices())as u64).context("actual aircraft mutable packet invoice")}
}

#[cfg(test)]
mod tests {
    #[test]
    fn daylight_keeps_the_same_real_rotors_and_airframe_at_both_details() {
        let glb = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/helicopters.glb");
        let bank = super::PreparedPoliceAir::prepare(&std::fs::read(glb).unwrap()).unwrap();
        for street in [false, true] {
            let page = bank.page(street);
            let mut by_part = [0; 3];
            for group in &page.groups {
                if super::casts_shadow(page, group) {
                    by_part[group.part as usize] += group.vertices;
                }
            }
            assert_eq!(by_part, [36_852, 420, 246]);
        }
    }
    #[test]
    fn full_aircraft_keys_keep_both_words_and_domains() {
        let police = super::Key::police(u64::MAX);
        let player = super::Key::player(sop_core::helicopter::Key::new(u32::MAX, u32::MAX).unwrap());
        assert!(police != player);
        assert!(police.epoch == player.epoch && police.serial == player.serial);
    }
    #[test]
    fn authentic_air_material_and_source_gun_search_shaders_validate() {
        for code in [super::shader().unwrap(), super::effect_shader().unwrap()] {
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        }
    }
}
