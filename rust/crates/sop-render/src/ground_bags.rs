//! Actual source dropped courier pictures. Core owns their IDs, ground/sink
//! height and lifetime. One separately owned carried picture follows the actual
//! walker body; it never receives a synthetic ground-bag ID or collision body.
crate::antialiasing::visit::fields!(ReadyGroundBags; legacy, source_pipeline; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::driving::{CourierColour, cycle::bags::BagColour};
use sop_world::models::cycles::PreparedParts;
#[cfg(test)]
use sop_world::models::cycles::BagPose;
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
pub const MAX_INSTANCES: usize = 128;
#[path="worn_bags_descriptor.rs"]
mod worn;
const RIDERS: usize = 48;
const SLOTS: usize = MAX_INSTANCES + 1 + RIDERS;
const GEOMETRY: &[u8; (4*worn::BODY as usize+14*worn::STRAPS as usize)*40] =
    include_bytes!("../../../assets/worn-bags-v1.bin");

#[derive(Clone,Copy)]
pub struct Worn {
    colour: BagColour,
    donor: usize,
    model: [[f32;4];4],
}
impl Worn {
    pub fn from_rig(colour: BagColour, source: &sop_world::models::avatar::AvatarSource,
        evaluator: &sop_world::models::avatar::AvatarEvaluator, root: glam::DMat4) -> Result<Self> {
        use glam::{DVec3,DMat4};
        let donor=source.choice.index();
        let [up,forward]=worn::FIT[donor];
        let index=source.rig.nodes.iter().position(|n|n.name=="Bip01_Spine2").context("courier spine")?;
        let spine=root * *evaluator.globals().get(index).context("courier pose bone")?;
        let cm=spine.x_axis.truncate().length().recip();
        let axes=DMat4::from_cols(DVec3::Y.extend(0.),DVec3::X.extend(0.),(-DVec3::Z).extend(0.),glam::DVec4::W);
        let model=(spine*DMat4::from_scale(DVec3::splat(cm))
            *DMat4::from_translation(glam::dvec3(up,forward,0.))*axes).as_mat4().to_cols_array_2d();
        crate::city_cycles::affine(model)?;
        Ok(Self{colour,donor,model})
    }
}
// car.ts boxGeometry applies SCALE after rotation and offset.
fn fixed(model:[[f32;4];4], ground:bool)->[[f32;4];4] {
    use glam::{Mat4,Vec3};
    let (at,lean)=if ground {(glam::vec3(0.,0.16,0.),std::f32::consts::FRAC_PI_2)}
        else {(glam::vec3(-0.21,0.9,0.),0.08)};
    (Mat4::from_cols_array_2d(&model)*Mat4::from_scale(Vec3::splat(1.35))
        *Mat4::from_translation(at)*Mat4::from_rotation_z(-lean)).to_cols_array_2d()
}
#[cfg(test)]
const COLOURS: [BagColour; 4] = [
    BagColour::Courier(CourierColour::Pink),
    BagColour::Courier(CourierColour::Green),
    BagColour::Courier(CourierColour::Blue),
    BagColour::Parcel,
];
fn colour_slot(colour: BagColour) -> usize {
    match colour {
        BagColour::Courier(CourierColour::Pink) => 0,
        BagColour::Courier(CourierColour::Green) => 1,
        BagColour::Courier(CourierColour::Blue) => 2,
        BagColour::Parcel => 3,
    }
}
// Source modern street figures use FIGURE_SIZE=1 rather than baked SCALE=1.35.
// Admit these established presentation units, never an arbitrary object scale.
fn picture_scale(m: glam::Mat4) -> Result<f32> {
    let length = m.x_axis.length();
    for scale in [1., 1. / 1.35] {
        if (length - scale).abs() < 0.0001 {
            return Ok(scale);
        }
    }
    anyhow::bail!("bag picture has an unsupported source unit scale")
}
#[derive(Clone, Copy)]
pub struct Instance {
    /// Actual Core bag ID, not a city actor identity.
    pub id: u64,
    pub colour: BagColour,
    /// T(x,height,-y)*Ry(heading), with the actual source figure-unit conversion.
    pub model: [[f32; 4]; 4],
}
#[derive(Clone, Copy)]
pub struct CarriedInstance {
    pub colour: BagColour,
    /// Unscaled walker body. The publication applies the car.ts fixed attachment.
    pub model: [[f32; 4]; 4],
}
fn validate_carried(instance: CarriedInstance) -> Result<()> {
    let m = crate::city_cycles::affine(instance.model)?;
    let scale = picture_scale(m)?;
    let axes = [m.x_axis, m.y_axis, m.z_axis];
    ensure!(
        axes.iter()
            .all(|a| (a.length_squared() - scale * scale).abs() < 0.001)
            && m.x_axis.dot(m.y_axis).abs() < 0.001
            && m.x_axis.dot(m.z_axis).abs() < 0.001
            && m.y_axis.dot(m.z_axis).abs() < 0.001
            && (m.determinant() - scale.powi(3)).abs() < 0.001,
        "carried bag expects the rigid walker body and source figure units"
    );
    Ok(())
}
#[derive(Clone, Copy)]
struct Tagged {
    colour: usize,
    model: [[f32; 4]; 4],
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub colour_counts: [usize; 4],
    pub carried_visible: bool,
    pub carried_colour: Option<BagColour>,
}
struct Frame {
    ids: Vec<u64>,
    tagged: Vec<Tagged>,
    packed: Vec<[[f32; 4]; 4]>,
    ranges: [Range<u32>; 4],
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            ids: Vec::with_capacity(MAX_INSTANCES),
            tagged: Vec::with_capacity(MAX_INSTANCES),
            packed: Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
        }
    }
    fn prepare(&mut self, instances: &[Instance]) -> Result<(Status, [Range<u32>; 4])> {
        ensure!(instances.len() <= MAX_INSTANCES, "ground bag capacity");
        self.ids.clear();
        for i in instances {
            ensure!(i.id > 0, "ground bag ID is unset");
            let m = crate::city_cycles::affine(i.model)?;
            let scale = picture_scale(m)?;
            // Ground pictures retain Source Y-only rotation and figure units.
            ensure!(
                m.y_axis.distance_squared(glam::Vec4::Y * scale) < 0.00000001
                    && m.x_axis.y == 0.
                    && m.z_axis.y == 0.
                    && (m.x_axis.length_squared() - scale * scale).abs() < 0.001
                    && (m.z_axis.length_squared() - scale * scale).abs() < 0.001
                    && m.x_axis.dot(m.z_axis).abs() < 0.001
                    && (m.determinant() - scale.powi(3)).abs() < 0.001,
                "ground bag expects source T*Ry and the actual figure units"
            );
            self.ids.push(i.id);
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate ground bag ID"
        );
        self.tagged.clear();
        let mut status = Status {
            visible: instances.len(),
            carried_visible: self.status.carried_visible,
            carried_colour: self.status.carried_colour,
            ..Default::default()
        };
        for i in instances {
            let colour = colour_slot(i.colour);
            self.tagged.push(Tagged {
                colour,
                model: i.model,
            });
            status.colour_counts[colour] += 1;
        }
        self.tagged.sort_unstable_by_key(|i| i.colour);
        self.packed.clear();
        let ranges = std::array::from_fn(|colour| {
            let start = self.packed.len() as u32;
            for i in &self.tagged {
                if i.colour == colour {
                    self.packed.push(i.model);
                }
            }
            start..self.packed.len() as u32
        });
        Ok((status, ranges))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.ids.capacity() * 8
            + self.tagged.capacity() * size_of::<Tagged>()
            + self.packed.capacity() * 64
    }
}
const VERTEX: &str = r#"
fn bag_normal(m:mat4x4<f32>,n:vec3<f32>)->vec3<f32>{let a=m[0].xyz;let b=m[1].xyz;let c=m[2].xyz;let bc=cross(b,c);return (bc*n.x+cross(c,a)*n.y+cross(a,b)*n.z)/dot(a,bc);}
@vertex fn vs_bag(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) painted:f32,@location(4) m0:vec4<f32>,@location(5) m1:vec4<f32>,@location(6) m2:vec4<f32>,@location(7) m3:vec4<f32>)->Output{
 let model=mat4x4<f32>(m0,m1,m2,m3);let world=model*vec4(position,1.);var out:Output;out.clip=camera.view_projection*world;out.normal=bag_normal(model,normal);out.color=color;
 BAG_WORLD
 BAG_DEPTH
 return out;
}
"#;
pub fn shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut s = match profile {
        None => include_str!("../../../shaders/mesh.wgsl").to_owned(),
        Some(SourceProfile::BaseLightingNoPost) => source_shaders::shader(Family::World)?,
        Some(SourceProfile::BaseLightingAtmosphereNoPost) => {
            source_shaders::atmosphere_shader(Family::World)?
        }
    };
    let begin = s
        .find("@vertex fn vs_main")
        .context("bag source vertex moved")?;
    let end = s[begin..].find("@fragment").context("bag fragment moved")? + begin;
    let vertex = VERTEX
        .replace(
            "BAG_WORLD",
            if profile.is_some() {
                "out.world=world.xyz;"
            } else {
                ""
            },
        )
        .replace(
            "BAG_DEPTH",
            if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
                "out.view_depth=out.clip.w;"
            } else {
                ""
            },
        );
    s.replace_range(begin..end, &vertex);
    if profile.is_some(){
        crate::source_wear::remove_far_entry(&mut s)?;
        let avatar=include_str!("../../../shaders/avatar.wgsl");
        let (_,brdf)=avatar.split_once("fn material_roughness(").context("courier roughness")?;
        let (brdf,_)=brdf.split_once("fn standard_light(").context("courier GGX")?;
        let standard=if profile==Some(SourceProfile::BaseLightingAtmosphereNoPost) {
            source_shaders::atmosphere_shader(Family::Avatar)?
        }else{source_shaders::shader(Family::Avatar)?};
        let (_,lighting)=standard.split_once("fn standard_light(").context("courier lighting")?;
        let (lighting,_)=lighting.split_once("@fragment fn fs_body").context("courier standard")?;
        let old="source_lambert(in.color,normalize(in.normal),in.world)";
        ensure!(s.contains(old),"bag shading seam");
        s=s.replace(old,"standard_light(in.color,normalize(in.normal),in.world,material_roughness(.62,dpdx(in.normal),dpdy(in.normal)))");
        s.push_str("fn material_roughness(");
        s.push_str(brdf);
        s.push_str("fn standard_light(");
        s.push_str(&lighting.replace("material.flags.w","0."));
    }
    Ok(s)
}
fn layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const V: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32];
    const I: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4];
    [
        wgpu::VertexBufferLayout {
            array_stride: 40,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &V,
        },
        wgpu::VertexBufferLayout {
            array_stride: 64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &I,
        },
    ]
}
struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
pub struct ReadyGroundBags {
    source: PreparedParts,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    geometry: wgpu::Buffer,
    carried_donor: Option<usize>,
    riders: [Option<(BagColour,usize)>;RIDERS],
    instances: wgpu::Buffer,
    legacy: crate::sun_shadows::Pipeline,
    source_pipeline: Option<crate::sun_shadows::Pipeline>,
    _empty_layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    frame: Frame,
}
pub const CPU_CAPACITY_BYTES:usize=size_of::<ReadyGroundBags>()+MAX_INSTANCES*(8+size_of::<Tagged>()+size_of::<[[f32;4];4]>());
pub fn source_gpu_bytes(_source:&PreparedParts)->usize{
    GEOMETRY.len()+SLOTS*64
}
impl ReadyGroundBags {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.instances.size()}
    pub fn owns(&self, s: &PreparedParts) -> bool {
        std::ptr::eq(
            self.source.bag(CourierColour::Pink),
            s.bag(CourierColour::Pink),
        )
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "bag renderer/generation mismatch"
        );
        match (&self.scene, &r.source_scene) {
            (Some(a), Some(b)) => {
                r.check_source_owner(b)?;
                ensure!(
                    Arc::ptr_eq(&a.token, b.city_token())
                        && a.profile == b.profile()
                        && a.samples == b.sample_count(),
                    "bag scene/profile owner mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("bag source profile changed"),
        };
        Ok(())
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.instances.size()+self.geometry.size()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>() + self.frame.cpu_bytes()
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
    ) {
        if self.frame.status.visible == 0 && !self.frame.status.carried_visible && self.riders[0].is_none() {
            return;
        }
        p.set_pipeline(if source {
            self.source_pipeline.as_ref().unwrap()
        } else {
            &self.legacy
        });
        if source {
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, &self.empty, &[]);
        }
        self.draw_instances(p, stats);
    }
    fn draw_instances<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats) {
        p.set_vertex_buffer(0,self.geometry.slice(..));
        p.set_vertex_buffer(1,self.instances.slice(..));
        for (i,range) in self.frame.ranges.iter().enumerate() {
            if range.is_empty(){continue}
            let start=i as u32*worn::BODY;
            p.draw(start..start+worn::BODY,range.clone());
            stats.actor_draws+=1;
            stats.ground_bag_draws+=1;
            stats.triangles+=u64::from(worn::BODY)*u64::from(range.end-range.start)/3;
        }
        stats.ground_bag_instances+=self.frame.status.visible as u64;
        let mut draw=|slot:usize,colour:BagColour,donor:Option<usize>|{
            let i=slot as u32;
            let start=colour_slot(colour) as u32*worn::BODY;
            p.draw(start..start+worn::BODY,i..i+1);
            let mut draws=1;
            stats.triangles+=u64::from(worn::BODY)/3;
            if let Some(id)=donor {
                let start=4*worn::BODY+id as u32*worn::STRAPS;
                p.draw(start..start+worn::STRAPS,i..i+1);
                stats.triangles+=u64::from(worn::STRAPS)/3;
                draws+=1;
            }
            stats.actor_draws+=draws;
            stats.carried_bag_draws+=draws;
            stats.carried_bag_instances+=1;
        };
        if let Some(colour)=self.frame.status.carried_colour {
            draw(MAX_INSTANCES,colour,self.carried_donor);
        }
        for (i,&(colour,id)) in self.riders.iter().map_while(Option::as_ref).enumerate(){
            draw(MAX_INSTANCES+1+i,colour,Some(id));
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
    ) {
        if self.frame.status.visible == 0 && !self.frame.status.carried_visible && self.riders[0].is_none() {
            return;
        }
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if source {
            self.source_pipeline.as_ref().unwrap()
        } else {
            &self.legacy
        }));
        if source {
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, &self.empty, &[]);
        }
        self.draw_instances(p, stats);
    }
}
fn pipeline(
    r: &Renderer,
    code: String,
    empty: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    samples: u32,
) -> crate::sun_shadows::Pipeline {
    let mut groups = vec![Some(&r.camera_layout)];
    if let Some(s) = shared {
        groups.extend([Some(empty), Some(empty), Some(s)]);
    }
    let layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("source ground bag layouts"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
        label: Some("source bag Lambert vertex colors"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    },r.shadow_quality());
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("retained source ground bags"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_bag"),
                compilation_options: Default::default(),
                buffers: &layouts().map(Some),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if shared.is_some() {
                        SCENE_FORMAT
                    } else {
                        r.format
                    },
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
    pub async fn prepare_ground_bags(&self, s: &PreparedParts) -> Result<ReadyGroundBags> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let l = self.device.limits();
        ensure!(
            l.max_vertex_buffers >= 2
                && l.max_vertex_attributes >= 8
                && l.max_vertex_buffer_array_stride >= 64
                && l.max_buffer_size >= (SLOTS * 64) as u64,
            "ground bag vertex/instance limits"
        );
        ensure!(source_gpu_bytes(s)<=1024*1024 && GEOMETRY.len() as u64<=l.max_buffer_size,"courier mesh budget");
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
                .context("bag lighting missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("bag atmosphere missing")?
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
        let geometry=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
            label:Some("Source courier fabric and fitted straps"),
            contents:GEOMETRY, usage:wgpu::BufferUsages::VERTEX,
        });
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained ground bag poses"),
            size: (SLOTS * 64) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bag unused slots"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bag unused slots"),
            layout: &empty_layout,
            entries: &[],
        });
        let legacy = pipeline(self, legacy_code, &empty_layout, None, 1);
        let source_pipeline = source_code.map(|code| {
            pipeline(
                self,
                code,
                &empty_layout,
                shared,
                scene.as_ref().unwrap().samples,
            )
        });
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("ground bag GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadyGroundBags {
            source: s.clone(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            geometry, carried_donor:None, riders:[None;RIDERS],
            instances,
            legacy,
            source_pipeline,
            _empty_layout: empty_layout,
            empty,
            frame: Frame::new(),
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_ground_bags(&mut self, ready: ReadyGroundBags, s: &PreparedParts) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "ground bag asset owner mismatch");
        self.ground_bags = Some(ready);
        Ok(())
    }
    pub fn update_ground_bags(&mut self, instances: &[Instance]) -> Result<()> {
        self.ground_bags
            .as_ref()
            .context("ground bag bank not prepared")?
            .check(self)?;
        let b = self.ground_bags.as_mut().unwrap();
        let (status, ranges) = b.frame.prepare(instances)?;
        if !b.frame.packed.is_empty() {
            for model in &mut b.frame.packed {*model=fixed(*model,true);}
            let bytes = bytemuck::cast_slice(&b.frame.packed);
            self.queue.write_buffer(&b.instances, 0, bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += 1;
            }
        }
        b.frame.status = status;
        b.frame.ranges = ranges;
        Ok(())
    }
    /// This separate reserved slot cannot be erased by the independent ground
    /// update, and cannot displace any of the 128 genuine dropped bag IDs.
    pub fn update_carried_bag(&mut self, instance: Option<CarriedInstance>) -> Result<()> {
        if let Some(instance) = instance {
            validate_carried(instance)?;
        }
        self.ground_bags
            .as_ref()
            .context("bag bank missing")?
            .check(self)?;
        let b = self.ground_bags.as_mut().unwrap();
        if let Some(instance) = instance {
            self.queue.write_buffer(
                &b.instances,
                (MAX_INSTANCES * 64) as u64,
                bytemuck::bytes_of(&fixed(instance.model,false)),
            );
        }
        b.carried_donor=None;
        b.frame.status.carried_visible = instance.is_some();
        b.frame.status.carried_colour = instance.map(|i| i.colour);
        Ok(())
    }
    pub fn wear_player_bag(&mut self, bag: Worn)->Result<()> {
        self.ground_bags.as_ref().context("player courier bank")?.check(self)?;
        let b=self.ground_bags.as_mut().unwrap();
        self.queue.write_buffer(&b.instances,(MAX_INSTANCES*64) as u64,bytemuck::bytes_of(&bag.model));
        b.carried_donor=Some(bag.donor);
        b.frame.status.carried_visible=true;
        b.frame.status.carried_colour=Some(bag.colour);
        Ok(())
    }
    pub fn wear_rider_bags(&mut self, bags:&[Worn])->Result<()> {
        ensure!(bags.len()<=RIDERS,"courier rider budget");
        self.ground_bags.as_ref().context("rider courier bank")?.check(self)?;
        let b=self.ground_bags.as_mut().unwrap();
        b.riders.fill(None);
        if bags.is_empty(){return Ok(())}
        let mut models=[[[0f32;4];4];RIDERS];
        for (i,bag) in bags.iter().enumerate(){
            b.riders[i]=Some((bag.colour,bag.donor));
            models[i]=bag.model;
        }
        self.queue.write_buffer(&b.instances,((MAX_INSTANCES+1)*64)as u64,bytemuck::cast_slice(&models[..bags.len()]));
        Ok(())
    }
    pub fn ground_bags_ready(&self) -> bool {
        self.ground_bags
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    pub fn ground_bag_status(&self) -> Option<Status> {
        self.ground_bags.as_ref().map(|b| b.frame.status)
    }
    pub fn retained_ground_bag_buffer_bytes(&self) -> u64 {
        self.ground_bags
            .as_ref()
            .map_or(0, ReadyGroundBags::buffer_bytes)
    }
    /// Staging/handles; immutable PreparedParts is shared with the host/cycle kit.
    pub fn retained_ground_bag_cpu_bytes(&self) -> usize {
        self.ground_bags
            .as_ref()
            .map_or(0, ReadyGroundBags::retained_cpu_bytes)
    }
    pub(crate) fn check_ground_bags_source(&self) -> Result<()> {
        if let Some(b) = &self.ground_bags
            && (b.frame.status.visible > 0 || b.frame.status.carried_visible || b.riders[0].is_some())
        {
            b.check(self)?;
            ensure!(
                b.source_pipeline.is_some(),
                "ground bag source profile not prepared"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn instance(id: u64, colour: BagColour) -> Instance {
        Instance {
            id,
            colour,
            model: (glam::DMat4::from_translation(glam::dvec3(3., 7.25, -8.))
                * glam::DMat4::from_rotation_y(0.7))
            .as_mat4()
            .to_cols_array_2d(),
        }
    }
    #[test]
    fn actual_four_colours_use_baked_geometry_and_unscaled_ground_sink_matrices() {
        let parts = PreparedParts::prepare().unwrap();
        let mut f = Frame::new();
        let mut input = [
            instance(8, COLOURS[2]),
            instance(1, COLOURS[0]),
            instance(6, COLOURS[1]),
            instance(9, COLOURS[3]),
        ];
        // Core already supplies the end-of-life sunk height; renderer neither
        // fades alpha nor re-applies SCALE/FIGURE_SIZE to the original picture.
        input[0].model[3][1] -= 0.25;
        let (s, r) = f.prepare(&input).unwrap();
        assert_eq!(s.visible, 4);
        assert_eq!(s.colour_counts, [1, 1, 1, 1]);
        assert_eq!(r, [0..1, 1..2, 2..3, 3..4]);
        assert_eq!(f.packed[2], input[0].model);
        assert_eq!(f.packed[2][3][1], 7.);
        assert_eq!(source_gpu_bytes(&parts),875_328);
        assert_ne!(
            bytemuck::cast_slice::<_, u8>(
                parts.bag_picture(COLOURS[0], BagPose::Ground).vertices()
            ),
            bytemuck::cast_slice::<_, u8>(
                parts.bag_picture(COLOURS[1], BagPose::Ground).vertices()
            )
        );
    }
    #[test]
    fn complete_reordered_frames_reuse_storage_and_rejections_preserve_last_draw() {
        let mut f = Frame::new();
        let mut input: Vec<_> = (0..MAX_INSTANCES)
            .map(|i| instance(i as u64 + 1, COLOURS[i % 4]))
            .collect();
        let cap = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            let (s, r) = f.prepare(&input).unwrap();
            f.status = s;
            f.ranges = r;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), cap);
        let old = bytemuck::cast_slice::<_, u8>(&f.packed).to_vec();
        for edit in 0..4 {
            let mut bad = input[0];
            match edit {
                0 => bad.id = 0,
                1 => bad.model[3][0] = f32::NAN,
                2 => bad.model[0][0] *= 1.35,
                _ => bad.model = glam::Mat4::from_rotation_x(0.1).to_cols_array_2d(),
            };
            assert!(f.prepare(&[bad]).is_err());
        }
        assert!(f.prepare(&[input[0], input[0]]).is_err());
        input.push(instance(999, COLOURS[0]));
        assert!(f.prepare(&input).is_err());
        assert_eq!(bytemuck::cast_slice::<_, u8>(&f.packed), old);
        assert_eq!(f.status.visible, MAX_INSTANCES);
        let (s, r) = f.prepare(&[]).unwrap();
        assert_eq!(s.visible, 0);
        assert!(r.iter().all(Range::is_empty));
    }
    #[test]
    fn carried_body_allows_flight_rotation_and_ground_updates_preserve_its_slot() {
        let matrix = (glam::Mat4::from_translation(glam::vec3(7., 4., -12.))
            * glam::Mat4::from_euler(glam::EulerRot::XYZ, 0.1, 0.7, -0.2))
        .to_cols_array_2d();
        let mut carried = CarriedInstance {
            colour: BagColour::Parcel,
            model: matrix,
        };
        validate_carried(carried).unwrap();
        let street = glam::Mat4::from_cols_array_2d(&matrix)
            * glam::Mat4::from_scale(glam::Vec3::splat(1. / 1.35));
        validate_carried(CarriedInstance {
            colour: BagColour::Parcel,
            model: street.to_cols_array_2d(),
        })
        .unwrap();
        let mut ground = instance(1, BagColour::Parcel);
        let unscaled = glam::Mat4::from_cols_array_2d(&ground.model);
        ground.model =
            (unscaled * glam::Mat4::from_scale(glam::Vec3::splat(1. / 1.35))).to_cols_array_2d();
        assert_eq!(ground.model[3], unscaled.to_cols_array_2d()[3]);
        Frame::new().prepare(&[ground]).unwrap();
        let mut frame = Frame::new();
        frame.status.carried_visible = true;
        frame.status.carried_colour = Some(carried.colour);
        let (status, _) = frame.prepare(&[]).unwrap();
        assert!(status.carried_visible);
        assert_eq!(status.carried_colour, Some(BagColour::Parcel));
        for bad in [
            glam::Mat4::from_scale(glam::Vec3::splat(1.35)),
            glam::Mat4::from_scale(glam::vec3(-1., 1., 1.)),
        ] {
            carried.model = bad.to_cols_array_2d();
            assert!(validate_carried(carried).is_err());
        }
        carried.model = matrix;
        carried.model[3][0] = f32::NAN;
        assert!(validate_carried(carried).is_err());
    }
    #[test]
    fn bag_lambert_opaque_shader_and_retained_matrix_stream_match_all_profiles() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = shader(profile).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            assert!(module.entry_points.iter().any(|e| e.name == "vs_bag"));
            assert!(code.contains("out.color=color;"));
            assert!(!code.contains("FIGURE_SIZE"));
        }
        let l = layouts();
        assert_eq!((l[0].array_stride, l[1].array_stride), (40, 64));
        assert_eq!(l[1].attributes[3].shader_location, 7);
        fn compile_send(r: &Renderer, p: &PreparedParts) {
            fn send(_: impl Send) {}
            send(r.prepare_ground_bags(p));
        }
        let _ = compile_send;
    }
}
