//! Fixed formed hatch: source compact motion/appearance and readiness-owned GPU data.
use crate::pipeline_builds::PipelineBuild as _;
mod filtering;
use anyhow::{Context, Result, ensure};
use sop_world::models::HatchFittings;
use std::f64::consts::TAU;
pub const ROLL_CENTRE: f32 = 0.44;
#[derive(Clone, Copy, Debug)]
pub struct HatchAppearance {
    pub linear: [f32; 3],
    pub lamps: u32,
}
impl HatchAppearance {
    pub fn from_hex(hex: &str, lamps: u32) -> Result<Self> {
        ensure!(
            hex.len() == 7
                && hex.starts_with('#')
                && hex[1..].bytes().all(|c| c.is_ascii_hexdigit()),
            "hatch paint must be #rrggbb"
        );
        ensure!(lamps < crate::car_environment::frame::PACKED_LIMIT, "hatch lamp bits exceed supported source flags");
        let mut linear = [0.; 3];
        for (i, v) in linear.iter_mut().enumerate() {
            let value = u8::from_str_radix(&hex[1 + i * 2..3 + i * 2], 16)? as f64 / 255.;
            *v = if value < 0.04045 {
                (value / 12.92) as f32
            } else {
                ((value + 0.055) / 1.055).powf(2.4) as f32
            };
        }
        Ok(Self { linear, lamps })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct HatchWheels {
    pub roll: [f32; 4],
    pub level: [f32; 4],
    pub shift: [f32; 4],
}
/// Source CarPool wheelTravel state. Updated once by the host render extraction;
/// never advances gameplay or reads a retired world/tile object.
#[derive(Clone, Copy)]
pub struct HatchMotion {
    position: [f64; 2],
    angle: f64,
    external_offset:Option<f64>,
    plate: u32,
    front: f64,
    rear: f64,
    track: f64,
    radius: f64,
}
fn js_round(v: f64) -> f64 {
    let floor = v.floor();
    if v - floor < 0.5 { floor } else { floor + 1. }
}
fn uint32(v: f64) -> u32 {
    v.rem_euclid(4294967296.) as u32
}
/// Source CarPool first visible position, before any f32 render conversion.
pub fn registration_number(position:[f64;2])->u32 {
    let hash = uint32(js_round(position[0] * 100.)).wrapping_mul(73856093)
        ^ uint32(js_round(position[1] * 100.)).wrapping_mul(19349663);
    100000 + hash % 900000
}
impl HatchMotion {
    /// External mover supplies wheel phase/travel. Retain the same registration
    /// and history storage; do not integrate a second distance-based phase.
    pub fn external(&mut self,position:[f64;2],steering:f64,rotation:f64)->Result<HatchWheels>{
        ensure!(position.into_iter().chain([steering,rotation]).all(f64::is_finite),"invalid external Hatch wheel readback");
        let offset=*self.external_offset.get_or_insert(self.angle);
        self.position=position;self.angle=(offset-rotation)%TAU;
        Ok(HatchWheels{roll:[self.angle.cos()as f32,self.angle.sin()as f32,steering.sin()as f32,-(self.plate as f32)],level:[0.,0.,0.,1.],shift:[0.;4]})
    }
    /// Called only after preparing a sampled external wheel picture. Leave
    /// the draw packet untouched and retain the accepted angle for handoff.
    pub fn retain_external_phase(&mut self, rotation: f64) -> Result<()> {
        ensure!(rotation.is_finite(), "invalid accepted wheel rotation");
        let offset = self.external_offset.context("missing accepted external wheel")?;
        self.angle = (offset - rotation) % TAU;
        Ok(())
    }
    pub fn external_offset(&self)->Option<f64>{self.external_offset}
    pub fn new(fittings: &HatchFittings, position: [f64; 2]) -> Result<Self> {
        Self::from_mounts(&fittings.wheel_mounts, position)
    }
    /// Same source wheelTravel state for another actual model's authored mounts.
    pub fn from_mounts(mounts: &[f64; 16], position: [f64; 2]) -> Result<Self> {
        ensure!(
            position
                .iter()
                .all(|v| v.is_finite() && (v * 100.).is_finite())
                && (position[0] + position[1]).is_finite(),
            "invalid hatch motion origin"
        );
        let m = *mounts;
        let (front, rear, track, radius) = (m[0], m[8], 2. * m[2].abs(), m[1]);
        ensure!(
            [front, rear, track, radius].iter().all(|v| v.is_finite())
                && front > rear
                && track > 0.
                && radius > 0.,
            "invalid hatch axle fitting"
        );

        Ok(Self {
            position,
            angle: (position[0] + position[1]) % TAU,
            external_offset:None,
            plate: registration_number(position),
            front,
            rear,
            track,
            radius,
        })
    }
    pub fn registration(&self) -> u32 {
        self.plate
    }
    pub fn update(
        &mut self,
        position: [f64; 2],
        heading: f64,
        steering: f64,
        travel: [f64; 4],
    ) -> Result<HatchWheels> {
        ensure!(
            position
                .iter()
                .chain([&heading, &steering])
                .chain(&travel)
                .all(|v| v.is_finite()),
            "invalid hatch motion input"
        );
        let distance = (position[0] - self.position[0]) * heading.cos()
            + (position[1] - self.position[1]) * heading.sin();
        let angle = (self.angle - distance / self.radius) % TAU;
        let [fl, fr, rl, rr] = travel;
        let pitch = (fl + fr - rl - rr) / 2. / (self.front - self.rear);
        let right = (fr + rr - fl - rl) / 2. / self.track;
        // Source Euler XYZ(-right,0,pitch), kept double precision until upload.
        let (sx, cx) = (-right / 2.).sin_cos();
        let (sz, cz) = (pitch / 2.).sin_cos();
        let level = [sx * cz, -sx * sz, cx * sz, cx * cz].map(|v| v as f32);
        let lift = (fl + fr + rl + rr) / 4. - pitch * (self.front + self.rear) / 2.;
        let twist = ((fl - fr - rl + rr) / 4.).clamp(-0.12, 0.12);
        let result = HatchWheels {
            roll: [
                angle.cos() as f32,
                angle.sin() as f32,
                (steering.sin() + 2. * js_round(twist / 0.0025)) as f32,
                -(self.plate as f32),
            ],
            level,
            shift: [0., lift as f32, 0., 0.],
        };
        ensure!(
            result
                .roll
                .iter()
                .chain(&result.level)
                .chain(&result.shift)
                .all(|v| v.is_finite()),
            "hatch wheel output overflow"
        );
        self.external_offset=None;
        self.position = position;
        self.angle = angle;
        Ok(result)
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HatchPose {
    pub model: [[f32; 4]; 4],
    pub paint: [f32; 4],
    pub doors: [f32; 4],
    pub roll: [f32; 4],
    pub level: [f32; 4],
    pub shift: [f32; 4],
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Default,bytemuck::Pod,bytemuck::Zeroable)]
pub struct ExternalWheels {pub values:[[f32;4];4]}
impl ExternalWheels {
    pub fn from_readback(rotation:[f64;4],travel:[f64;4],steering:[f64;4])->Result<Self>{
        ensure!(rotation.into_iter().chain(travel).chain(steering).all(f64::is_finite),"nonfinite external wheel state");
        let out=Self{values:std::array::from_fn(|i|[(-rotation[i]).rem_euclid(TAU)as f32,travel[i]as f32,steering[i]as f32,1.])};out.validate()?;Ok(out)
    }
    pub(crate) fn validate(&self)->Result<()>{ensure!(self.values.iter().flatten().all(|v|v.is_finite())&&self.values.iter().all(|v|v[3]==0.||v[3]==1.),"invalid external wheel upload");Ok(())}
}
/// Original uniform and near per-instance adapters share these actual-wheel
/// expressions while preserving the Source compact pose stride.
pub(crate) fn external_wheel_shader(input:&str)->Result<String>{
    // include_str follows checkout line endings. Normalize the actual complete
    // assembled source before matching the checked semantic fragments.
    let mut s=input.replace("\r\n","\n");
    let uniform="@group(1) @binding(2) var registration_sampler:sampler;";
    ensure!(s.matches(uniform).count()==1,"external wheel binding contract");
    s=s.replacen(uniform,&format!("{uniform}\nstruct ExternalWheels {{values:array<vec4<f32>,4>}};\n@group(1) @binding(3) var<uniform> external_wheels:ExternalWheels;\nfn external_wheel_id(h:vec3<f32>)->u32{{return select(2u,0u,h.x>0.)+select(0u,1u,h.y>0.);}}"),1);
    let head="fn roll_wheel(p:vec3<f32>,hinge:vec3<f32>)->vec3<f32> {";
    ensure!(s.matches(head).count()==1,"external wheel rotation contract");
    s=s.replacen(head,&format!("{head}\n let actual=external_wheels.values[external_wheel_id(hinge)];\n if(actual.w>0.5){{let c=cos(actual.x);let sn=sin(actual.x);var spun=p;if(hinge.z>=-1.){{spun=vec3(c*p.x-sn*p.y,sn*p.x+c*p.y,p.z);}}let cs=cos(actual.z);let st=sin(actual.z);return vec3(cs*spun.x+st*spun.z,spun.y,-st*spun.x+cs*spun.z);}}"),1);
    let old="  p.y+=sign(-hinge.x*hinge.y)*.0025*floor((car.roll.z+1.)*.5);\n  if(car.roll.w<0.){let pivot=vec3(0.,.44,0.);p=pivot+wheel_level(p-pivot)+car.shift.xyz;n=wheel_level(n);}";
    ensure!(s.matches(old).count()==1,"external wheel suspension contract");
    s=s.replacen(old,"  let actual=external_wheels.values[external_wheel_id(hinge)];\n  if(actual.w>0.5){p.y+=actual.y;}else{\n  p.y+=sign(-hinge.x*hinge.y)*.0025*floor((car.roll.z+1.)*.5);\n  if(car.roll.w<0.){let pivot=vec3(0.,.44,0.);p=pivot+wheel_level(p-pivot)+car.shift.xyz;n=wheel_level(n);}}",1);
    Ok(s)
}
/// Original and its sun caster use the SAME bounded Source blow functions as near cars.
pub(crate) fn original_body_shader(input:&str, source_profile:bool)->Result<String>{
    let mut source=external_wheel_shader(input)?;
    let rows=crate::near_city_cars::dents::WGSL.replace("@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;","@group(1) @binding(4) var<uniform> original_dents:DentRows;").replace("dents_bank[instance].","original_dents.");
    source.push_str(&rows);
    let start="var p=position;var n=normal;var out:Output;";
    ensure!(source.matches(start).count()==1,"Original Source dent vertex contract");
    source=source.replacen(start,&format!("{start}\n if hinge.z>=0. {{n=dent_normal(p,n,0u);p+=dent_move(p,0u);}}"),1);
    let wheel="p=axle+roll_wheel";ensure!(source.matches(wheel).count()==1,"Original Source dent wheel contract");
    source=source.replacen(wheel,"n=dent_normal(axle,n,0u);let bent=dent_wheel(axle,0u);\n p=axle+bent+roll_wheel",1);
    if source_profile {
        source = crate::car_environment::hatch_family(&source, "car.paint.w")?;
    }
    crate::near_city_cars::street_finish(source)
}
impl HatchPose {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.paint[3].is_finite()
                && self.paint[3].fract() == 0.
                && (0.0..crate::car_environment::frame::PACKED_LIMIT as f32).contains(&self.paint[3]),
            "invalid hatch lamp flags"
        );
        Self::new(
            self.model,
            HatchAppearance {
                linear: [self.paint[0], self.paint[1], self.paint[2]],
                lamps: self.paint[3] as u32,
            },
            self.doors,
            HatchWheels {
                roll: self.roll,
                level: self.level,
                shift: self.shift,
            },
        )?;
        ensure!(
            (100000.0..=999999.).contains(&-self.roll[3]) && self.roll[3].fract() == 0.,
            "invalid hatch registration"
        );
        let length = self.level.iter().map(|v| v * v).sum::<f32>();
        ensure!(
            (length - 1.).abs() < 0.001
                && (self.roll[0] * self.roll[0] + self.roll[1] * self.roll[1] - 1.).abs() < 0.001,
            "invalid hatch wheel rotation"
        );
        // The fourth holds what a car carries and how dirty it is (city_cars/kit.rs).
        ensure!(
            self.shift[0] == 0.
                && self.shift[2] == 0.
                && self.shift[3].fract() == 0.
                && (0.0..(2u32 << crate::city_cars::kit::OLD) as f32).contains(&self.shift[3]),
            "unsupported hatch shift components"
        );
        ensure!(
            (-97.0..=97.).contains(&self.roll[2]),
            "invalid hatch steering/travel packing"
        );
        Ok(())
    }
    pub fn new(
        model: [[f32; 4]; 4],
        appearance: HatchAppearance,
        doors: [f32; 4],
        wheels: HatchWheels,
    ) -> Result<Self> {
        ensure!(
            model.iter().flatten().all(|v| v.is_finite())
                && model[0][3] == 0.
                && model[1][3] == 0.
                && model[2][3] == 0.
                && model[3][3] == 1.,
            "invalid hatch affine matrix"
        );
        for a in 0..3 {
            for b in a..3 {
                let dot = model[a][0] * model[b][0]
                    + model[a][1] * model[b][1]
                    + model[a][2] * model[b][2];
                ensure!(
                    (dot - if a == b { 1. } else { 0. }).abs() < 0.001,
                    "hatch model matrix must be rigid"
                );
            }
        }
        ensure!(
            appearance
                .linear
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.).contains(v))
                && appearance.lamps < crate::car_environment::frame::PACKED_LIMIT,
            "invalid hatch appearance"
        );
        ensure!(
            doors
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.1).contains(v)),
            "invalid hatch door angle"
        );
        ensure!(
            wheels
                .roll
                .iter()
                .chain(&wheels.level)
                .chain(&wheels.shift)
                .all(|v| v.is_finite()),
            "invalid hatch wheel state"
        );
        Ok(Self {
            model,
            paint: [
                appearance.linear[0],
                appearance.linear[1],
                appearance.linear[2],
                appearance.lamps as f32,
            ],
            doors,
            roll: wheels.roll,
            level: wheels.level,
            shift: wheels.shift,
        })
    }
}

use crate::{
    Renderer,
    diagnostics::DrawStats,
    tunnel_materials::{self, TextureChain},
};
use sop_world::models::{HatchSurface, Model, ModelIdentity, PreparedHatch};
use std::{ops::Range, sync::Arc};
use wgpu::util::DeviceExt;

/// Inactive, complete immutable resources. Dropping this leaves the active car
/// intact. Installation checks both renderer and immutable model ownership.
/// One additional actual Source Hatch binding; immutable mesh/materials stay shared.
pub(super) struct HatchInstance {
    pose: wgpu::Buffer,
    wheels: wgpu::Buffer,
    dents: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pub(super) ready: bool,
    pub(super) id: Option<sop_core::city_identity::CityActorId>,
    pub(super) cockpit: bool,
    _credit: sop_core::network::GraphMemory,
}
pub const HATCH_INSTANCE_GPU_BYTES: usize = 144 + 64 + 256;
/// Whole extra binding header and two upload payloads (including recovery overlap).
pub const fn hatch_instance_cpu_bytes() -> usize {
    std::mem::size_of::<HatchInstance>() + 2 * HATCH_INSTANCE_GPU_BYTES
}
pub struct ReadyHatch {
    pub(super) secondary: Option<HatchInstance>,
    owner: ModelIdentity,
    renderer: Arc<()>,
    vertices: wgpu::Buffer,
    markers: wgpu::Buffer,
    indices: wgpu::Buffer,
    pose: wgpu::Buffer,
    external_wheels:wgpu::Buffer,
    external_active:bool,
    dents:wgpu::Buffer,
    last_dents:crate::near_city_cars::dents::Dents,
    pose_ready: bool,
    _texture: wgpu::Texture,
    _sampler: wgpu::Sampler,
    bind: wgpu::BindGroup,
    pub(super) layout: wgpu::BindGroupLayout,
    pipelines: [wgpu::RenderPipeline; 2],
    opaque: Range<u32>,
    glazing: Range<u32>,
    texture_bytes: u64,
    /// Peak CPU mip payload during preparation; dropped before Ready returns.
    pub preparation_chain_bytes: u64,
}
impl ReadyHatch {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.pose.size()+self.external_wheels.size()+self.dents.size()+self.secondary.as_ref().map_or(0,|_|HATCH_INSTANCE_GPU_BYTES as u64)}
    pub(crate) fn pose_ready(&self) -> bool { self.pose_ready }
    pub(crate) fn registration_resources(&self) -> (&wgpu::Texture, &wgpu::Sampler, u64) {
        (&self._texture, &self._sampler, self.texture_bytes)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.secondary.as_ref().map_or(0,|_|HATCH_INSTANCE_GPU_BYTES as u64)+self.vertices.size() + self.markers.size() + self.indices.size() + self.pose.size()+self.external_wheels.size()+self.dents.size()
    }
    pub fn texture_bytes(&self) -> u64 {
        self.texture_bytes
    }
    /// Logical GPU payload, excluding opaque driver/pipeline overhead.
    pub fn retained_bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes()
    }
    pub fn owns(&self, model: &Model) -> bool {
        model.owns(&self.owner)
    }
    pub(super) fn draw_secondary_with<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
        pipeline: &'a wgpu::RenderPipeline,
    ) {
        let Some(i) = self
            .secondary
            .as_ref()
            .filter(|i| i.ready)
        else {
            return;
        };
        let range = if glazing {
            self.glazing.clone()
        } else {
            self.opaque.clone()
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &i.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.markers.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        stats.triangles += u64::from(range.end - range.start) / 3;
        stats.actor_draws += 1;
        pass.draw_indexed(range, 0, 0..1);
    }
    pub(super) fn secondary_glazing_visible(&self)->bool{self.secondary.as_ref().is_some_and(|i|i.ready&&!i.cockpit)}
    pub(super) fn draw_secondary<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
    ) {
        if glazing && !self.secondary_glazing_visible(){return;}
        self.draw_secondary_with(pass, glazing, stats, &self.pipelines[usize::from(glazing)]);
    }
    pub(super) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
    ) {
        self.draw_with(pass, glazing, stats, &self.pipelines[usize::from(glazing)]);
    }
    pub(super) fn draw_with<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
        pipeline: &'a wgpu::RenderPipeline,
    ) {
        // A prepared bank may bootstrap streaming before the restored body's
        // real world pose exists. No placeholder pose can reach a draw.
        if !self.pose_ready { return; }
        let range = if glazing {
            self.glazing.clone()
        } else {
            self.opaque.clone()
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.markers.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        stats.triangles += u64::from(range.end - range.start) / 3;
        stats.actor_draws += 1;
        pass.draw_indexed(range, 0, 0..1);
    }
}
pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const BODY: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
    const MARKERS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![5=>Float32x3,6=>Float32];
    [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<sop_world::models::ActorVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &BODY,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<sop_world::models::HatchVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &MARKERS,
        },
    ]
}
pub fn registration_chain(max_dimension: u32) -> Result<TextureChain> {
    // Source Canvas2D output, not a replacement font rasterizer at game startup.
    let rgba = sop_world::unpack(include_bytes!("../assets/registration.rgba.gz"))?;
    TextureChain::from_rgba(512, 64, rgba, max_dimension)
}
pub fn registration_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source registration clamp/aniso4"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
/// Exact retained recipe, before any device allocation. The same registration
/// mip chain and buffer sizes are used by prepare_hatch below.
pub fn source_gpu_bytes(source:&PreparedHatch)->Result<u64>{
    source.validate()?;
    let buffers=source.model.vertices.len()*68+source.markers.len()*16+source.model.indices.len()*4+144+64+256;
    Ok(buffers as u64+registration_chain(4096)?.bytes() as u64)
}
impl Renderer {
    /// Complete preparation before application readiness/atomic model swap.
    /// No filesystem IO; every first-deploy resource is retained here.
    pub async fn prepare_hatch(&self, source: &PreparedHatch) -> Result<ReadyHatch> {
        self.prepare_hatch_with_pair(source,None).await
    }
    pub async fn prepare_hatch_pair(&self,source:&PreparedHatch,budget:&sop_core::network::GraphBudget)->Result<ReadyHatch>{self.prepare_hatch_with_pair(source,Some(budget)).await}
    async fn prepare_hatch_with_pair(&self, source:&PreparedHatch,budget:Option<&sop_core::network::GraphBudget>)->Result<ReadyHatch>{
        source.validate()?;
        let pair_credit=budget.map(|b|b.reserve_memory(hatch_instance_cpu_bytes())).transpose()?;
        ensure!(
            source.draws.len() == 2
                && source.draws[0].surface == HatchSurface::Opaque
                && source.draws[1].surface == HatchSurface::Glazing,
            "unsupported hatch draw families"
        );
        tunnel_materials::validate_capabilities(
            self.adapter
                .get_texture_format_features(tunnel_materials::TEXTURE_FORMAT),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let limits = self.device.limits();
        ensure!(
            limits.max_vertex_buffers >= 2
                && limits.max_vertex_attributes >= 7
                && limits.max_vertex_buffer_array_stride >= 68
                && limits.max_uniform_buffer_binding_size >= 256
                && limits.max_bind_groups >= 2
                && limits.max_uniform_buffers_per_shader_stage >= 4
                && limits.max_bindings_per_bind_group >= 5
                && limits.max_sampled_textures_per_shader_stage >= 1
                && limits.max_samplers_per_shader_stage >= 1,
            "hatch vertex/uniform limits unsupported"
        );
        let sizes = [
            source.model.vertices.len() * 68,
            source.markers.len() * 16,
            source.model.indices.len() * 4,
            144,
            64,
            256,
            if pair_credit.is_some(){HATCH_INSTANCE_GPU_BYTES}else{1},
        ];
        ensure!(
            sizes
                .iter()
                .all(|&bytes| bytes > 0 && bytes as u64 <= limits.max_buffer_size)
                && sizes.iter().sum::<usize>() <= 64 * 1024 * 1024,
            "hatch GPU streams exceed device/preparation budget"
        );
        let chain = registration_chain(limits.max_texture_dimension_2d)?;
        let shader_code=original_body_shader(include_str!("../../../shaders/hatch.wgsl"),false)?;
        let oom_scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("formed hatch material layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(144),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry{binding:4,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(256)},count:None},
                    wgpu::BindGroupLayoutEntry{binding:3,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(64)},count:None},
                ],
            });
        let default_dents=crate::near_city_cars::dents::Dents::default();
        let upload = |label, contents, usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
        };
        let vertices = upload(
            "retained formed hatch vertices",
            bytemuck::cast_slice(&source.model.vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let markers = upload(
            "retained formed hatch markers",
            bytemuck::cast_slice(&source.markers),
            wgpu::BufferUsages::VERTEX,
        );
        let indices = upload(
            "retained formed hatch indices",
            bytemuck::cast_slice(&source.model.indices),
            wgpu::BufferUsages::INDEX,
        );
        let pose = upload(
            "retained formed hatch pose",
            &[0u8; 144],
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let dents=upload("Original Source8 blow rows256",bytemuck::bytes_of(&default_dents),wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
        let external_wheels=upload("retained external Hatch wheels64",&[0u8;64],wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("source registration atlas"),
            size: wgpu::Extent3d {
                width: 512,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: chain.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: tunnel_materials::TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, mip) in chain.levels.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mip.width * 4),
                    rows_per_image: Some(mip.height),
                },
                wgpu::Extent3d {
                    width: mip.width,
                    height: mip.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        let sampler = self.device.create_sampler(&self.texture_filtering.sampler(registration_sampler()));
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained formed hatch"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pose.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry{binding:3,resource:external_wheels.as_entire_binding()},
                wgpu::BindGroupEntry{binding:4,resource:dents.as_entire_binding()},
            ],
        });
        let secondary=pair_credit.map(|credit|{
            let pose=upload("second actual Source Hatch pose144",&[0u8;144],wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
            let wheels=upload("second actual Source Hatch wheels64",&[0u8;64],wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
            let dents=upload("second actual Source Hatch dents256",bytemuck::bytes_of(&default_dents),wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
            let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("same formed Hatch second actual binding"),layout:&layout,entries:&[
                wgpu::BindGroupEntry{binding:0,resource:pose.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&view)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(&sampler)},wgpu::BindGroupEntry{binding:3,resource:wheels.as_entire_binding()},wgpu::BindGroupEntry{binding:4,resource:dents.as_entire_binding()}]});
            HatchInstance{pose,wheels,dents,bind,ready:false,id:None,cockpit:false,_credit:credit}
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("formed hatch"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let shader = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("hatch.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    shader_code.into(),
                ),
            },self.shadow_quality());
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare(self, |slot| {
            let glazing = slot == 1;
            self.device
                .build_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(if glazing {
                        "source hatch glazing single pass"
                    } else {
                        "source hatch opaque"
                    }),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &vertex_layouts().map(Some),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(if glazing { "fs_glazing" } else { "fs_opaque" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
                            blend: glazing.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!glazing),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
        }, street_variants::pop);
        // Guards are thread-local and !Send. Pop both in LIFO order before
        // awaiting either result, so native preparation can run in a Send task.
        let validation = scope.pop();
        let allocation = oom_scope.pop();
        let validation = validation.await;
        let allocation = allocation.await;
        for checked in workers {
            checked.await?;
        }
        if let Some(error) = validation.or(allocation) {
            anyhow::bail!("formed hatch GPU preparation: {error}");
        }
        Ok(ReadyHatch {
            secondary,
            owner: source.model.identity(),
            renderer: self.hatch_owner.clone(),
            vertices,
            markers,
            indices,
            pose,
            external_wheels,
            external_active:false,
            dents,last_dents:Default::default(),
            pose_ready: false,
            _texture: texture,
            _sampler: sampler,
            bind,
            layout,
            pipelines,
            opaque: source.draws[0].indices.clone(),
            glazing: source.draws[1].indices.clone(),
            texture_bytes: chain.bytes() as u64,
            preparation_chain_bytes: chain.bytes() as u64,
        })
    }
    pub fn install_hatch(
        &mut self,
        ready: ReadyHatch,
        model: &Model,
        initial: &HatchPose,
    ) -> Result<()> {
        self.install_hatch_bank(ready, model, Some(initial))
    }
    /// Install genuine geometry/registration for cold restore resource readiness.
    /// It remains undrawable until an actual validated pose is published.
    pub fn install_hatch_unposed(&mut self, ready: ReadyHatch, model: &Model) -> Result<()> {
        self.install_hatch_bank(ready, model, None)
    }
    fn install_hatch_bank(&mut self, mut ready: ReadyHatch, model: &Model, initial: Option<&HatchPose>) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            Arc::ptr_eq(&self.hatch_owner, &ready.renderer) && ready.owns(model),
            "hatch readiness owner mismatch"
        );
        ensure!(
            !self.actors.is_empty(),
            "foreground must be prepared before hatch activation"
        );
        if let Some(initial) = initial {
            initial.validate()?;
            self.queue.write_buffer(&ready.pose, 0, bytemuck::bytes_of(initial));
            ready.pose_ready = true;
        } else {
            self.original_hatch_visible = false;
        }
        // Fixed foreground car slot1 is replaced atomically, no double drawing.
        self.actors.truncate(1);
        self.hatch = Some(ready);
        self.original_hatch_cockpit = false;
        self.source_generation = generation;
        Ok(())
    }
    pub fn hatch_pose(&mut self, model: &Model, pose: &HatchPose) -> Result<()> {
        self.hatch_pose_with_external(model,pose,None)
    }
    pub fn hatch_pose_with_external(&mut self,model:&Model,pose:&HatchPose,external:Option<ExternalWheels>)->Result<()>{self.hatch_pose_with_damage(model,pose,external,Default::default())}
    pub fn hatch_pose_with_damage(&mut self, model:&Model,pose:&HatchPose,external:Option<ExternalWheels>,dents:crate::near_city_cars::dents::Dents)->Result<()> {
        let hatch = self
            .hatch
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("formed hatch not active"))?;
        ensure!(hatch.owns(model), "hatch model owner mismatch");
        pose.validate()?;dents.validate()?;
        let active=external.is_some();let external=external.unwrap_or_default();external.validate()?;
        let dent_write=dents!=hatch.last_dents;if dent_write{self.queue.write_buffer(&hatch.dents,0,bytemuck::bytes_of(&dents));hatch.last_dents=dents;}
        let wheel_write=active||hatch.external_active;
        if wheel_write{self.queue.write_buffer(&hatch.external_wheels,0,bytemuck::bytes_of(&external));}
        hatch.external_active=active;
        self.queue
            .write_buffer(&hatch.pose, 0, bytemuck::bytes_of(pose));
        hatch.pose_ready = true;
        if self.profiling {
            let mut upload = self.uploads.lock().unwrap();
            upload.0 += std::mem::size_of_val(pose) as u64+if wheel_write{64}else{0}+if dent_write{256}else{0};
            upload.1 += 1+u64::from(wheel_write)+u64::from(dent_write);
        }
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Hatch, [crate::dlss_nr::Actor::car(0, pose.model)]);
        Ok(())
    }
    pub fn clear_source_hatch(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::SecondHatch, []);
        if let Some(h) = &mut self.hatch
            && let Some(i) = &mut h.secondary
        {
            i.ready = false;
            i.id = None;
            i.cockpit = false;
        }
    }
    pub fn source_hatch_ready(&self) -> bool {
        self.hatch.as_ref().is_some_and(|h| h.secondary.is_some())
    }
    pub fn source_hatch_id(&self) -> Option<sop_core::city_identity::CityActorId> {
        self.hatch
            .as_ref()
            .and_then(|h| h.secondary.as_ref())
            .filter(|i| i.ready)
            .and_then(|i| i.id)
    }
    pub fn source_hatch_cockpit(
        &mut self,
        id: Option<sop_core::city_identity::CityActorId>,
    ) -> Result<()> {
        let actual = self.source_hatch_id();
        ensure!(
            id.is_none() || id == actual,
            "Source Hatch cockpit full identity"
        );
        if let Some(i) = self.hatch.as_mut().and_then(|h| h.secondary.as_mut()) {
            i.cockpit = id.is_some();
        }
        Ok(())
    }
    pub fn source_hatch_pose(
        &mut self,
        model: &Model,
        id: sop_core::city_identity::CityActorId,
        pose: &HatchPose,
        wheels: Option<ExternalWheels>,
        dents: crate::near_city_cars::dents::Dents,
    ) -> Result<()> {
        pose.validate()?;
        dents.validate()?;
        let wheels = wheels.unwrap_or_default();
        wheels.validate()?;
        let h = self
            .hatch
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("formed Hatch absent"))?;
        ensure!(h.owns(model), "Source Hatch immutable model identity");
        let i = h
            .secondary
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("second Hatch binding not prepaid"))?;
        self.queue
            .write_buffer(&i.pose, 0, bytemuck::bytes_of(pose));
        self.queue
            .write_buffer(&i.wheels, 0, bytemuck::bytes_of(&wheels));
        self.queue
            .write_buffer(&i.dents, 0, bytemuck::bytes_of(&dents));
        i.id = Some(id);
        i.ready = true;
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::SecondHatch, [crate::dlss_nr::Actor::car(id.encoded(), pose.model)]);
        Ok(())
    }
    pub fn hatch_active(&self) -> bool {
        self.hatch.is_some()
    }
    pub fn hatch_pose_ready(&self) -> bool {
        self.hatch.as_ref().is_some_and(ReadyHatch::pose_ready)
    }
    pub fn retained_hatch_buffer_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::buffer_bytes)
    }
    pub fn retained_hatch_texture_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::texture_bytes)
    }
    pub fn retained_hatch_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::retained_bytes)
    }
}

#[cfg(test)]mod external_tests{
 use super::*;
 #[test]fn external_wheels_keep_shared_pose_stride_and_validate_source_shader_variants(){
  let mounts=[1.2,0.3,-0.75,0.,1.2,0.3,0.75,0.,-1.2,0.3,-0.75,0.,-1.2,0.3,0.75,0.];
  let mut history=HatchMotion::from_mounts(&mounts,[2.7,-184.]).unwrap();let plate=history.registration();
  let first=history.external([3.,-184.],0.1,0.4).unwrap();let held=history.external([3.,-184.],0.1,0.4).unwrap();
  assert_eq!(first.roll,held.roll);assert_eq!(plate,history.registration());
  let mut sampled = history;
  let picture = sampled.external([3., -184.], 0.1, 0.2).unwrap();
  assert_ne!(picture.roll, first.roll);
  assert!(sampled.retain_external_phase(f64::NAN).is_err());
  sampled.retain_external_phase(0.4).unwrap();
  assert_eq!(sampled.angle, history.angle);
  let mut accepted = history;
  assert_eq!(
      sampled.update([3.1,-184.], 0., 0., [0.;4]).unwrap().roll,
      accepted.update([3.1,-184.], 0., 0., [0.;4]).unwrap().roll);
  assert!((history.external_offset().unwrap()-((2.7-184.)%TAU)).abs()<1e-12);
  let before=history.external_offset();
  assert!(history.update([f64::NAN,-184.],0.,0.,[0.;4]).is_err());assert_eq!(history.external_offset(),before,"refused extraction cannot change authority history");
  let legacy=history.update([3.,-184.],0.,0.1,[0.;4]).unwrap();assert_eq!(history.external_offset(),None);
  let imported=history.external([3.,-184.],0.1,0.).unwrap();assert_eq!(legacy.roll,imported.roll);assert_eq!(plate,history.registration());
  assert_eq!(std::mem::size_of::<HatchPose>(),144);assert_eq!(std::mem::size_of::<ExternalWheels>(),64);
  let actual=ExternalWheels::from_readback([1.,2.,3.,4.],[0.01,-0.02,0.03,-0.04],[0.2,0.3,0.,0.]).unwrap();
  assert_eq!(actual.values[0][2],0.2);assert_ne!(actual.values[0][0],actual.values[1][0]);
  assert!(ExternalWheels::from_readback([f64::NAN;4],[0.;4],[0.;4]).is_err());
  let mut shaders=vec![include_str!("../../../shaders/hatch.wgsl").to_owned(),crate::source_shaders::shader(crate::source_shaders::Family::Hatch).unwrap(),crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::Hatch).unwrap()];
  for (index,source) in shaders.drain(..).enumerate(){
   // These are the ACTUAL standalone and SourceScene/atmosphere production
   // assemblers, not a copied helper shader. Windows Root/QA uses CRLF.
   let lf=source.replace("\r\n","\n");
   let crlf=lf.replace("\n","\r\n");
   let expected=original_body_shader(&lf,index!=0).unwrap();
   assert!(expected.contains("street_glazing(in)") && expected.contains("street_opaque(in)"));
   for input in [&source,&crlf]{let source=original_body_shader(input,index!=0).unwrap();
   assert_eq!(source,expected,"checkout newlines changed production wheel assembly");
   let module=wgpu::naga::front::wgsl::parse_str(&source).unwrap();
   wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::empty()).validate(&module).unwrap();
   }
  }
 }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyHatch{pub(crate) fn probe_registration_sampler(&self)->&wgpu::Sampler{&self._sampler}}

#[cfg(test)]
mod kit_tests {
    use super::*;

    #[test]
    fn a_pose_carries_every_kit_and_nothing_else_in_its_shift() {
        let mut pose = HatchPose {
            model: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]],
            paint: [0.5, 0.5, 0.5, 0.],
            doors: [0.; 4],
            roll: [1., 0., 0., -123456.],
            level: [0., 0., 0., 1.],
            shift: [0.; 4],
        };
        pose.validate().unwrap();
        for seed in 0..500 {
            for class in sop_world::models::traffic::CLASSES {
                pose.shift[3] = crate::city_cars::kit::choose(class, seed, [0.5, 0.5, 0.5, 1.]) as f32;
                pose.validate().unwrap();
            }
        }
        for wrong in [-1., 0.5, f32::NAN, (2u32 << crate::city_cars::kit::OLD) as f32] {
            pose.shift[3] = wrong;
            assert!(pose.validate().is_err(), "{wrong}");
        }
    }
}
