//! Genuine source FigureKit/VAT + PARTS/Look fallback. This shares foreground
//! assets but owns its independent city-instance stream, never player state.
crate::antialiasing::visit::fields!(ReadySimplePeople; legacy, source; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
pub use sop_world::models::avatar::AvatarLook as Look;
use sop_world::models::{BakedSample, Model, ModelIdentity, figure_parts::PreparedFigureParts};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod role;
#[cfg(not(target_arch="wasm32"))]
mod shadows;
#[cfg(not(target_arch="wasm32"))]
pub const SHADOW_CPU_BYTES:usize=2*size_of::<Option<shadows::Proxy>>()
    +size_of::<sop_world::models::figure_parts::ShadowShape>()
    +size_of::<(wgpu::ShaderModule,wgpu::PipelineLayout)>()
    +size_of::<wgpu::RenderPipelineDescriptor<'static>>()
    +size_of::<wgpu::VertexBufferLayout<'static>>()
    +size_of::<wgpu::util::BufferInitDescriptor<'static>>()
    +size_of::<wgpu::PipelineLayoutDescriptor<'static>>()
    +2*size_of::<Option<&'static wgpu::BindGroupLayout>>();
/// Same static World envelope: current, candidate and complete immutable upload.
#[cfg(not(target_arch="wasm32"))]
pub const SHADOW_GPU_ALLOWANCE_BYTES:u64=3*120;
#[cfg(target_arch="wasm32")]
pub const SHADOW_GPU_ALLOWANCE_BYTES:u64=0;
#[cfg(not(target_arch="wasm32"))]
pub fn shadow_shader()->&'static str{shadows::WGSL}
pub const MAX_INSTANCES: usize = 1024;
/// Source max constructor room +callback pictures +mounted/self/inspector stream.
pub const MAX_SOURCE_INSTANCES: usize = sop_core::crowd::population::PEOPLE
    * sop_core::crowd::population::MAX_FACTOR + sop_core::crowd::population::EXTRA_PICTURES + 64 + 2;
pub const INSTANCE_BYTES: usize = 160;
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    /// ORIGINAL rigid source root, without SCALE or FIGURE_SIZE.
    pub frame: [[f32; 4]; 4],
    pub sample: BakedSample,
    /// Actual source order: shirt, trousers, skin, hair. Convert once, cold.
    pub look: Look,
    pub figure_size: f32,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Packed {
    model: [[f32; 4]; 4],
    sample: BakedSample,
    skin: [f32; 4],
    shirt: [f32; 4],
    trousers: [f32; 4],
    hair: [f32; 4],
}
const _: () = assert!(size_of::<Packed>() == INSTANCE_BYTES);
/// Same FigureKit payload for a role's already-paid mixed pose bank. Validation
/// is shared with the ordinary stream; there is no second animation evaluator.
#[cfg(not(target_arch="wasm32"))]
pub(crate) fn pack(i:&Instance,rows:u32)->Result<Packed>{
    let m=crate::city_cycles::affine(i.frame)?;
    for a in 0..3{for b in a..3{ensure!((m.col(a).truncate().dot(m.col(b).truncate())-if a==b{1.}else{0.}).abs()<0.001,"simple person requires original rigid frame");}}
    ensure!(i.figure_size.is_finite()&&i.figure_size>0.&&i.figure_size<=1.35,"invalid source figure size");
    ensure!(i.sample.rows.iter().all(|r|*r<rows)&&i.sample.mix[3]==1.&&i.sample.mix[..3].iter().all(|v|v.is_finite()&&(0.0..=1.).contains(v)),"invalid source simple VAT sample");
    i.look.validate()?;
    let c=&i.look.colors;let rgba=|n,w|[c[n],c[n+1],c[n+2],w];
    Ok(Packed{model:(glam::DMat4::from_cols_array_2d(&i.frame.map(|c|c.map(f64::from)))*glam::DMat4::from_scale(glam::DVec3::splat(sop_world::models::cycles::SOURCE_SCALE))).as_mat4().to_cols_array_2d(),sample:i.sample,skin:rgba(6,i.figure_size),shirt:rgba(0,f32::from(i.look.sleeves)),trousers:rgba(3,0.),hair:rgba(9,0.)})
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub capacity: usize,
}
struct Frame {
    _memory: Option<sop_core::network::GraphMemory>,
    ids: Vec<u64>,
    packed: Vec<Packed>,
    rows: u32,
    status: Status,
}
impl Frame {
    #[cfg(test)]
    fn new(rows: u32) -> Self { Self::new_capacity(rows, MAX_INSTANCES, None) }
    fn new_capacity(rows: u32, capacity: usize, memory: Option<sop_core::network::GraphMemory>) -> Self {
        Self {
            _memory: memory,
            ids: Vec::with_capacity(capacity),
            packed: Vec::with_capacity(capacity),
            rows,
            status: Status {
                capacity,
                ..Default::default()
            },
        }
    }
    fn prepare(&mut self, instances: &[Instance]) -> Result<Status> {
        ensure!(
            instances.len() <= self.status.capacity,
            "simple person instance capacity"
        );
        self.ids.clear();
        for i in instances {
            let m = crate::city_cycles::affine(i.frame)?;
            for a in 0..3 {
                for b in a..3 {
                    ensure!(
                        (m.col(a).truncate().dot(m.col(b).truncate())
                            - if a == b { 1. } else { 0. })
                        .abs()
                            < 0.001,
                        "simple person requires original rigid frame"
                    );
                }
            }
            ensure!(
                i.figure_size.is_finite() && i.figure_size > 0. && i.figure_size <= 1.35,
                "invalid source figure size"
            );
            ensure!(
                i.sample.rows.iter().all(|r| *r < self.rows)
                    && i.sample.mix[3] == 1.
                    && i.sample.mix[..3]
                        .iter()
                        .all(|v| v.is_finite() && (0.0..=1.).contains(v)),
                "invalid source simple VAT sample"
            );
            i.look.validate()?;
            self.ids.push(i.id.encoded());
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate simple person identity"
        );
        // All fallible validation is complete before the previous payload changes.
        self.packed.clear();
        for i in instances {
            let colors = &i.look.colors;
            let rgba = |offset, w| [colors[offset], colors[offset + 1], colors[offset + 2], w];
            self.packed.push(Packed {
                model: (glam::DMat4::from_cols_array_2d(&i.frame.map(|c| c.map(f64::from)))
                    * glam::DMat4::from_scale(glam::DVec3::splat(
                        sop_world::models::cycles::SOURCE_SCALE,
                    )))
                .as_mat4()
                .to_cols_array_2d(),
                sample: i.sample,
                skin: rgba(6, i.figure_size),
                shirt: rgba(0, f32::from(i.look.sleeves)),
                trousers: rgba(3, 0.),
                hair: rgba(9, 0.),
            });
        }
        Ok(Status {
            capacity: self.status.capacity,
            visible: instances.len(),
        })
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.ids.capacity() * 8 + self.packed.capacity() * INSTANCE_BYTES
    }
}
const VERTEX: &str = r#"
struct SimplePerson {model:mat4x4<f32>,rows:vec4<u32>,blend:vec4<f32>,skin:vec4<f32>,shirt:vec4<f32>,trousers:vec4<f32>,hair:vec4<f32>};
@group(1) @binding(0) var<storage,read> people:array<SimplePerson>;
@group(1) @binding(1) var position_frames:texture_2d<f32>;
@group(1) @binding(2) var normal_frames:texture_2d<f32>;
fn simple_vat(table:texture_2d<f32>,v:u32,p:SimplePerson)->vec3<f32>{
 let a=mix(textureLoad(table,vec2<i32>(i32(v),i32(p.rows.x)),0).xyz,textureLoad(table,vec2<i32>(i32(v),i32(p.rows.y)),0).xyz,p.blend.x);
 let b=mix(textureLoad(table,vec2<i32>(i32(v),i32(p.rows.z)),0).xyz,textureLoad(table,vec2<i32>(i32(v),i32(p.rows.w)),0).xyz,p.blend.y);
 return mix(a,b,p.blend.z);
}
fn simple_normal(m:mat4x4<f32>,n:vec3<f32>)->vec3<f32>{let a=m[0].xyz;let b=m[1].xyz;let c=m[2].xyz;let bc=cross(b,c);return (bc*n.x+cross(c,a)*n.y+cross(a,b)*n.z)/dot(a,bc);}
@vertex fn vs_simple(@builtin(vertex_index) vertex:u32,@builtin(instance_index) index:u32,@location(0) part:u32)->Output{
 let p=people[index];let local=simple_vat(position_frames,vertex,p)*min(1.,p.skin.w/length(p.model[0].xyz));
 let world=p.model*vec4(local,1.);var out:Output;out.clip=camera.view_projection*world;
 out.normal=simple_normal(p.model,normalize(simple_vat(normal_frames,vertex,p)));
 var tint=p.hair.rgb;
 switch part{case 0u:{tint=p.skin.rgb;}case 1u:{tint=p.shirt.rgb;}case 2u:{tint=select(p.skin.rgb,p.shirt.rgb,p.shirt.w>.5);}case 3u:{tint=p.trousers.rgb;}case 4u:{tint=vec3(.02,.018,.016);}default:{}}
 out.color=tint;
 SIMPLE_WORLD
 SIMPLE_DEPTH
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
        .context("simple source vertex moved")?;
    let end = s[begin..]
        .find("@fragment")
        .context("simple source fragment moved")?
        + begin;
    let vertex = VERTEX
        .replace(
            "SIMPLE_WORLD",
            if profile.is_some() {
                "out.world=world.xyz;"
            } else {
                ""
            },
        )
        .replace(
            "SIMPLE_DEPTH",
            if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
                "out.view_depth=out.clip.w;"
            } else {
                ""
            },
        );
    s.replace_range(begin..end, &vertex);
    if profile.is_some(){crate::source_wear::remove_far_entry(&mut s)?;}
    Ok(s)
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    validate_capacity_limits(l, MAX_INSTANCES)
}
fn validate_capacity_limits(l: &wgpu::Limits, capacity: usize) -> Result<()> {
    ensure!(capacity > 0 && capacity <= MAX_SOURCE_INSTANCES, "Source simple person capacity");
    ensure!(
        l.max_bind_groups >= 2
            && l.max_bindings_per_bind_group >= 3
            && l.max_storage_buffers_per_shader_stage >= 1
            && l.max_sampled_textures_per_shader_stage >= 2
            && l.max_storage_buffer_binding_size >= (capacity * INSTANCE_BYTES) as u64
            && l.max_buffer_size >= (capacity * INSTANCE_BYTES) as u64
            && l.max_vertex_buffers >= 1
            && l.max_vertex_attributes >= 1
            && l.max_vertex_buffer_array_stride >= 4,
        "simple VAT storage/texture/vertex limits"
    );
    Ok(())
}
struct Scene {
    token: Arc<()>,
    profile: SourceProfile,
    samples: u32,
}
#[cfg(not(target_arch="wasm32"))]
struct SourceQueue{dirty:std::sync::atomic::AtomicBool,pending:Arc<std::sync::atomic::AtomicU8>}
#[cfg(not(target_arch="wasm32"))]
pub const SOURCE_QUEUE_CPU_BYTES:usize=6*std::mem::size_of::<Box<dyn FnOnce()+Send>>()+std::mem::size_of::<Option<SourceQueue>>()+(std::mem::size_of::<std::sync::atomic::AtomicU8>()+2*std::mem::size_of::<usize>()).next_multiple_of(std::mem::align_of::<usize>());
// One resident allowance. Each additional prefix must have its own CPU
// callback and GPU loan. Bits are independent as ACKs can arrive during draw.
#[cfg(not(target_arch="wasm32"))]
const BASE: u8 = 1;
#[cfg(not(target_arch="wasm32"))]
const EXTRA: u8 = 2;
#[cfg(not(target_arch="wasm32"))]
const LAST: u8 = 4;
#[cfg(not(target_arch="wasm32"))]
const ALL_SLOTS: u8 = BASE | EXTRA | LAST;
#[cfg(not(target_arch="wasm32"))]
const _: () = assert!(ALL_SLOTS.count_ones() as u64 == crate::navigation_indicators::QUEUE_IMAGES);
#[cfg(not(target_arch="wasm32"))]
fn staging_slot(pending: u8, paid: bool) -> Option<u8> {
    if pending & BASE == 0 { return Some(BASE); }
    if !paid { return None; }
    [EXTRA, LAST].into_iter().find(|bit| pending & bit == 0)
}
#[cfg(not(target_arch="wasm32"))]
pub struct PoseLoan {
    gpu: sop_world::streaming::TemporaryGpu,
    cpu: sop_world::streaming::TemporaryCpu,
}
#[cfg(not(target_arch="wasm32"))]
impl PoseLoan {
    fn reserve<T>(cache: &sop_world::streaming::Cache<T>, bytes: usize) -> Option<Self> {
        let cpu = cache.reserve_temporary_cpu(SOURCE_QUEUE_CPU_BYTES + std::mem::size_of::<Self>())?;
        let gpu = cache.reserve_temporary_gpu(bytes)?;
        Some(Self { gpu, cpu })
    }
}

#[cfg(not(target_arch="wasm32"))]
fn finish_slot(pending:&std::sync::atomic::AtomicU8, slot:u8) {
    let before = pending.fetch_and(!slot, std::sync::atomic::Ordering::Release);
    debug_assert_eq!(before & slot, slot);
}

#[cfg(all(test, not(target_arch="wasm32")))]
mod staging_tests {
    use super::*;
    use sop_world::streaming::{Budget,Cache};

    #[test]
    fn three_distinct_credits_survive_all_ack_orders_and_never_admit_a_fourth() {
        let bytes = SOURCE_QUEUE_CPU_BYTES + std::mem::size_of::<PoseLoan>();
        let cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:2*bytes,gpu_bytes:8192}).unwrap();
        for first in [BASE, EXTRA, LAST] {
            for second in [BASE, EXTRA, LAST].into_iter().filter(|s|*s!=first) {
                let pending = std::sync::atomic::AtomicU8::new(ALL_SLOTS);
                let mut loans = [None, PoseLoan::reserve(&cache,4096), PoseLoan::reserve(&cache,4096)];
                assert!(loans[1..].iter().all(Option::is_some));
                assert_eq!(cache.cpu_headroom(),0);
                assert_eq!(cache.gpu_limit(),0);
                assert_eq!(staging_slot(ALL_SLOTS,true),None);
                let mut mask = ALL_SLOTS;
                for bit in [first, second, ALL_SLOTS ^ first ^ second] {
                    drop(loans[bit.trailing_zeros() as usize].take());
                    finish_slot(&pending,bit);
                    mask ^= bit;
                    assert_eq!(pending.load(std::sync::atomic::Ordering::Acquire),mask);
                    assert_eq!(staging_slot(mask,false), (mask & BASE == 0).then_some(BASE));
                    if bit == first {assert_eq!(staging_slot(mask,true),Some(bit));}
                    let free = 2 - (mask & !BASE).count_ones() as usize;
                    assert_eq!(cache.cpu_headroom(),free*bytes);
                    assert_eq!(cache.gpu_limit(),free*4096);
                }
            }
        }
    }

    #[test]
    fn only_a_fully_paid_second_frame_can_overlap() {
        let bytes = SOURCE_QUEUE_CPU_BYTES + std::mem::size_of::<PoseLoan>();
        let cache=Cache::<()>::new(Budget{tiles:1,jobs:1,cpu_bytes:bytes,gpu_bytes:4096}).unwrap();
        assert_eq!(staging_slot(0,false),Some(BASE));
        assert_eq!(staging_slot(BASE,false),None);
        assert!(PoseLoan::reserve(&cache,4097).is_none());
        assert_eq!(cache.cpu_headroom(),bytes);
        let loan=PoseLoan::reserve(&cache,4096).unwrap();
        assert_eq!(cache.cpu_headroom(),0);
        assert_eq!(cache.gpu_limit(),0);
        assert_eq!(staging_slot(BASE,true),Some(EXTRA));
        let full=BASE|EXTRA;
        assert_eq!(staging_slot(full,false),None);
        assert!(PoseLoan::reserve(&cache,1).is_none());
        // Both completion orders, including re-use of the base credit
        // before the second callback, leave the other packet outstanding.
        for first in [BASE,EXTRA] {
            let pending=std::sync::atomic::AtomicU8::new(full);
            finish_slot(&pending,first);
            let remaining=pending.load(std::sync::atomic::Ordering::Acquire);
            assert_eq!(remaining,full^first);
            assert_eq!(staging_slot(remaining, false), (first==BASE).then_some(BASE));
            finish_slot(&pending,remaining);
            assert_eq!(pending.load(std::sync::atomic::Ordering::Acquire),0);
        }
        drop(loan);
        assert_eq!(cache.cpu_headroom(),bytes);
        assert_eq!(cache.gpu_limit(),4096);
    }
}
pub struct ReadySimplePeople {
    #[cfg(not(target_arch="wasm32"))]
    source_queue:Option<SourceQueue>,
    #[cfg(not(target_arch="wasm32"))]
    shadow:Option<shadows::Proxy>,
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    indices: wgpu::Buffer,
    positions: wgpu::Texture,
    normals: wgpu::Texture,
    count: u32,
    parts: wgpu::Buffer,
    instances: wgpu::Buffer,
    bind: wgpu::BindGroup,
    _layout: wgpu::BindGroupLayout,
    _empty_layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    legacy: crate::sun_shadows::Pipeline,
    source: Option<crate::sun_shadows::Pipeline>,
    frame: Frame,
}
/// Existing 1024 Source fallback stream, without duplicating its borrowed VAT.
pub const CPU_CAPACITY_BYTES:usize=size_of::<ReadySimplePeople>()+MAX_INSTANCES*(8+size_of::<Packed>());
pub fn source_gpu_bytes(parts:&PreparedFigureParts)->usize{parts.parts().len()*4+MAX_INSTANCES*INSTANCE_BYTES}
impl ReadySimplePeople {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn simple_shadow_ready(&self)->bool{self.shadow.is_some()}
    fn shadow_buffer_bytes(&self)->u64{
        #[cfg(not(target_arch="wasm32"))]
        {self.shadow.as_ref().map_or(0,|p|p.vertices.size()+p.indices.size())}
        #[cfg(target_arch="wasm32")]
        {0}
    }
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.instances.size()}
    pub fn owns(&self, m: &Model) -> bool {
        m.owns(&self.owner)
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "simple people renderer/generation mismatch"
        );
        let a = r
            .actors
            .first()
            .context("simple source figure resources missing")?;
        ensure!(
            a.indices == self.indices
                && a.position_frames == self.positions
                && a.normal_frames == self.normals,
            "simple foreground shared resources replaced"
        );
        match (&self.scene, &r.source_scene) {
            (Some(a), Some(b)) => {
                r.check_source_owner(b)?;
                ensure!(
                    Arc::ptr_eq(&a.token, b.city_token())
                        && a.profile == b.profile()
                        && a.samples == b.sample_count(),
                    "simple people source scene changed"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("simple people source profile changed"),
        };
        Ok(())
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
        if self.frame.status.visible == 0 {
            return;
        }
        p.set_pipeline(if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        });
        p.set_bind_group(1, &self.bind, &[]);
        if source {
            p.set_bind_group(2, &self.empty, &[]);
        }
        p.set_vertex_buffer(0, self.parts.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..self.count, 0, 0..self.frame.status.visible as u32);
        stats.actor_draws += 1;
        stats.simple_person_draws += 1;
        stats.simple_person_instances += self.frame.status.visible as u64;
        stats.triangles += u64::from(self.count) * self.frame.status.visible as u64 / 3;
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        simple: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        #[cfg(not(target_arch="wasm32"))]
        if source&&simple {self.shadow.as_ref().expect("checked Source FigureKit stand-in").draw(self,p,stats);return;}
        #[cfg(target_arch="wasm32")]
        let _=simple;
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        }));
        p.set_bind_group(1, &self.bind, &[]);
        if source {
            p.set_bind_group(2, &self.empty, &[]);
        }
        p.set_vertex_buffer(0, self.parts.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..self.count, 0, 0..self.frame.status.visible as u32);
        stats.actor_draws += 1;
        stats.simple_person_draws += 1;
        stats.simple_person_instances += self.frame.status.visible as u64;
        stats.triangles += u64::from(self.count) * self.frame.status.visible as u64 / 3;
    }
}
fn pipeline(
    r: &Renderer,
    code: String,
    layout: &wgpu::BindGroupLayout,
    empty: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    samples: u32,
) -> crate::sun_shadows::Pipeline {
    let mut groups = vec![Some(&r.camera_layout), Some(layout)];
    if let Some(s) = shared {
        groups.extend([Some(empty), Some(s)]);
    }
    let layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("source simple people layouts"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
        label: Some("source simple people VAT/PARTS/Look"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    },r.shadow_quality());
    const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0=>Uint32];
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("retained source simple people"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_simple"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 4,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                })],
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
    /// Actual Native stand-in owner; detailed character kits are independent.
    pub fn people_shadows_ready(&self)->bool{
        #[cfg(not(target_arch="wasm32"))]
        {self.simple_people.as_ref().is_some_and(|p|p.simple_shadow_ready()&&p.check(self).is_ok())}
        #[cfg(target_arch="wasm32")]
        {false}
    }
    pub async fn prepare_simple_people(
        &self,
        model: &Model,
        parts: &PreparedFigureParts,
    ) -> Result<ReadySimplePeople> {
        self.prepare_simple_people_bounded(model, parts, MAX_INSTANCES, None).await
    }
    /// Actual Native population invoice is retained with this CPU frame through
    /// GPU recovery. Existing model/VAT owners and GPU buffers remain separate.
    pub async fn prepare_source_people(
        &self, model: &Model, parts: &PreparedFigureParts, capacity: usize,
        budget: &sop_core::network::GraphBudget,
    ) -> Result<ReadySimplePeople> {
        self.prepare_simple_people_bounded(model, parts, capacity, Some(budget)).await
    }
    async fn prepare_simple_people_bounded(
        &self, model: &Model, parts: &PreparedFigureParts, capacity: usize,
        budget: Option<&sop_core::network::GraphBudget>,
    ) -> Result<ReadySimplePeople> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        validate_capacity_limits(&self.device.limits(), capacity)?;
        let memory = budget.map(|b| b.reserve_memory(size_of::<Frame>() + capacity * (8 + INSTANCE_BYTES) + 64)).transpose()?;
        ensure!(
            parts.owns(model),
            "simple figure parts/model owner mismatch"
        );
        let a = self
            .actors
            .first()
            .context("prepare foreground FigureKit before simple people")?;
        ensure!(
            model.owns(&a.model_owner) && a.source_actions,
            "simple people need matching complete foreground VAT"
        );
        let atlas = model
            .baked_actions()
            .context("simple model has no baked actions")?;
        ensure!(
            parts.parts().len() == model.vertices.len()
                && parts.parts().len() as u32 == atlas.width
                && atlas.rows == a.position_frames.height()
                && atlas.rows == a.normal_frames.height(),
            "simple figure atlas/parts dimensions"
        );
        let bytes = parts.parts().len() * 4 + capacity * INSTANCE_BYTES;
        ensure!(
            bytes <= 1024 * 1024 + capacity.saturating_sub(MAX_INSTANCES) * INSTANCE_BYTES
                && (parts.parts().len() * 4) as u64 <= self.device.limits().max_buffer_size,
            "simple people extra GPU budget/part stream limit"
        );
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
                .context("simple lighting missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("simple atmosphere missing")?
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
        #[cfg(not(target_arch="wasm32"))]
        let shadow_shape=scene.as_ref().map(|_|parts.shadow_shape(model)).transpose()?;
        #[cfg(not(target_arch="wasm32"))]
        ensure!(shadow_shape.is_none()||self.device.limits().max_vertex_buffer_array_stride>=12,"Source FigureKit stand-in vertex limits");
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let part_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("actual source figure PARTS"),
                contents: bytemuck::cast_slice(parts.parts()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained simple person instances"),
            size: (capacity * INSTANCE_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("source simple VAT/instances"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(
                                (capacity * INSTANCE_BYTES) as u64,
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });
        let views = [
            a.position_frames.create_view(&Default::default()),
            a.normal_frames.create_view(&Default::default()),
        ];
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shared source figure VAT plus city instances"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: instances.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
            ],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("simple unused material"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("simple unused material"),
            layout: &empty_layout,
            entries: &[],
        });
        let legacy = pipeline(self, legacy_code, &layout, &empty_layout, None, 1);
        #[cfg(not(target_arch="wasm32"))]
        let shadow=shadow_shape.as_ref().map(|s|shadows::Proxy::new(self,&layout,s));
        let source = source_code.map(|code| {
            pipeline(
                self,
                code,
                &layout,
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
            anyhow::bail!("simple people preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadySimplePeople {
            #[cfg(not(target_arch="wasm32"))]
            source_queue:scene.as_ref().map(|_|SourceQueue{dirty:std::sync::atomic::AtomicBool::new(false),pending:Arc::new(std::sync::atomic::AtomicU8::new(0))}),
            #[cfg(not(target_arch="wasm32"))]
            shadow,
            owner: model.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            indices: a.indices.clone(),
            positions: a.position_frames.clone(),
            normals: a.normal_frames.clone(),
            count: a.count,
            parts: part_buffer,
            instances,
            bind,
            _layout: layout,
            _empty_layout: empty_layout,
            empty,
            legacy,
            source,
            frame: Frame::new_capacity(atlas.rows, capacity, memory),
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_simple_people(&mut self, ready: ReadySimplePeople, model: &Model) -> Result<()> {
        #[cfg(not(target_arch="wasm32"))]
        ensure!(self.police_people.iter().chain(&self.medical_people).chain(&self.fire_people).chain(&self.refuse_people).flatten().all(|p|!p.borrows_figure_kit()),"retire same-device role views before replacing their funded FigureKit");
        ready.check(self)?;
        ensure!(ready.owns(model), "simple people model owner mismatch");
        self.simple_people = Some(ready);
        Ok(())
    }
    pub fn update_simple_people(&mut self, model: &Model, instances: &[Instance]) -> Result<()> {
        let bank = self
            .simple_people
            .as_ref()
            .context("simple people not prepared")?;
        bank.check(self)?;
        ensure!(bank.owns(model), "simple update model owner mismatch");
        let bank = self.simple_people.as_mut().unwrap();
        let status = bank.frame.prepare(instances)?;
        #[cfg(not(target_arch="wasm32"))]
        if let Some(source)=&bank.source_queue{source.dirty.store(true,std::sync::atomic::Ordering::Release);bank.frame.status=status;return Ok(());}
        if !bank.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&bank.frame.packed);
            self.queue.write_buffer(&bank.instances, 0, bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += 1;
            }
        }
        bank.frame.status = status;
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn has_source_people_queue(&self)->bool{self.simple_people.as_ref().is_some_and(|bank|bank.scene.is_some()&&bank.source_queue.is_some())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn mark_source_people_dirty(&self){if let Some(source)=self.simple_people.as_ref().and_then(|bank|bank.source_queue.as_ref()){source.dirty.store(true,std::sync::atomic::Ordering::Release);}}
    /// Police and aircraft have their own recurring staging credits. Native
    /// Source draws can share the people fence because the CPU rows stay with
    /// the current bank until the last camera refresh preceding a draw.
    pub(crate) fn stage_service_poses(&self) -> bool {
        #[cfg(not(target_arch="wasm32"))]
        if self.has_source_people_queue() {
            self.mark_source_people_dirty();
            return true;
        }
        false
    }
    #[cfg(not(target_arch="wasm32"))]
    fn source_pose_bytes(&self) -> Option<usize> {
        let bank = self.simple_people.as_ref()?;
        let mut bytes = bank.queue_bytes();
        for role in self.police_people.iter().flatten().chain(&self.city_avatars) {
            bytes = bytes.checked_add(role.queue_bytes())?;
        }
        let bytes = bytes
            .checked_add(self.detailed_avatar.as_ref().map_or(0, |p| p.queue_bytes()))?
            .checked_add(self.police_cars.as_ref().map_or(0, |p| p.queue_bytes()))?
            .checked_add(self.police_air.as_ref().map_or(0, |p| p.queue_bytes()))?;
        usize::try_from(bytes).ok()
    }
    #[cfg(not(target_arch="wasm32"))]
    fn pending_poses(&self) -> u8 {
        self.simple_people.as_ref().and_then(|b| b.source_queue.as_ref())
            .map_or(0, |q| q.pending.load(std::sync::atomic::Ordering::Acquire))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn outstanding_pose_uploads(&self) -> u32 {
        self.pending_poses().count_ones()
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn pose_staging_full(&self, third: bool) -> bool {
        self.outstanding_pose_uploads() >= if third { 3 } else { 2 }
    }
    /// Recheck the live packet after extraction, before any write.
    #[cfg(not(target_arch="wasm32"))]
    pub fn source_pose_loan<T>(&self, cache: &sop_world::streaming::Cache<T>) -> Option<PoseLoan> {
        let mask = self.pending_poses();
        if mask & BASE == 0 || mask == ALL_SLOTS { return None }
        PoseLoan::reserve(cache, self.source_pose_bytes()?)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn resident_pose_slot_free(&self) -> bool {
        staging_slot(self.pending_poses(), false).is_some()
    }
    /// Capture and handoff always require all outstanding staging copies to retire.
    #[cfg(not(target_arch="wasm32"))]
    pub fn poll_source_simple_people(&self)->Result<bool>{
        if !self.source_simple_queue_ready(){self.device.poll(wgpu::PollType::Poll).context("Source simple actual Queue completion poll")?;}
        Ok(self.source_simple_queue_ready())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn source_simple_queue_ready(&self)->bool{self.pending_poses()==0}
    #[cfg(not(target_arch="wasm32"))]
    pub fn source_simple_queue_waiting_on_gpu(&self)->bool{self.pending_poses()!=0}
    #[cfg(not(target_arch="wasm32"))]
    pub fn source_simple_residency_bytes(&self)->Option<(usize,usize)>{self.simple_people.as_ref().filter(|b|b.scene.is_some()).map(|b|((b.parts.size()+b.instances.size())as usize,b.instances.size() as usize))}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn submit_with_source_people(
        &self, reservation: Option<PoseLoan>, command: wgpu::CommandBuffer,
    ) -> Result<wgpu::SubmissionIndex> {
        use std::sync::atomic::Ordering;
        let Some(bank)=self.simple_people.as_ref().filter(|b|b.scene.is_some())else{return Ok(self.queue.submit([command]));};
        let source=bank.source_queue.as_ref().expect("Source queue owner");
        if !source.dirty.load(Ordering::Acquire){return Ok(self.queue.submit([command]));}
        let paid = reservation.as_ref().is_some_and(|loan|
            loan.cpu.bytes() >= SOURCE_QUEUE_CPU_BYTES
                && self.source_pose_bytes().is_some_and(|bytes| loan.gpu.bytes() >= bytes));
        let slot = staging_slot(source.pending.load(Ordering::Acquire), paid)
            .context("Source simple people prior Queue write is pending")?;
        let mut wrote=self.flush_source_civilian_pose()?;wrote|=self.flush_source_foreground_pose()?;
        wrote |= self.flush_source_police_bodies();
        wrote |= self.flush_source_officers();
        wrote |= self.flush_source_aircraft();
        if !bank.frame.packed.is_empty(){
            let bytes=bytemuck::cast_slice(&bank.frame.packed);self.queue.write_buffer(&bank.instances,0,bytes);wrote=true;
            if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=bytes.len() as u64;u.1+=1;}
        }
        source.dirty.store(false,Ordering::Release);
        // Queue writes precede the command buffer in the same submission.
        // Retire each staging credit only after that submission completes.
        // A draw refused before encoding reaches here has made no pose writes.
        if wrote {
            let pending = source.pending.clone();
            let prior = pending.fetch_or(slot, Ordering::AcqRel);
            debug_assert_eq!(prior & slot, 0);
            let submitted = self.queue.submit([command]);
            if slot != BASE {
                let loan = reservation.expect("additional pose write must have a staging loan");
                self.queue.on_submitted_work_done(move || {
                    drop(loan);
                    finish_slot(&pending, slot);
                });
            } else {
                self.queue.on_submitted_work_done(move || finish_slot(&pending, BASE));
            }
            Ok(submitted)
        } else {
            Ok(self.queue.submit([command]))
        }
    }
    pub fn simple_people_ready(&self) -> bool {
        self.simple_people
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    /// Actual retained Figure/VAT owner as well as current device readiness.
    pub fn simple_people_owns(&self,model:&Model)->bool{
        self.simple_people.as_ref().is_some_and(|b|b.check(self).is_ok()&&b.owns(model))
    }
    pub fn simple_people_status(&self) -> Option<Status> {
        self.simple_people.as_ref().map(|b| b.frame.status)
    }
    /// Extra bank buffers, plus shared indices only if foreground no longer owns them.
    pub fn retained_simple_people_buffer_bytes(&self) -> u64 {
        self.simple_people.as_ref().map_or(0, |b| {
            b.parts.size()
                + b.instances.size()
                + b.shadow_buffer_bytes()
                + if self.actors.first().is_some_and(|a| a.indices == b.indices) {
                    0
                } else {
                    b.indices.size()
                }
        })
    }
    /// Shared foreground VAT charged once. Even an invalidated bank keeps its
    /// former textures alive until replacement, and is accounted here then.
    pub fn retained_simple_people_texture_bytes(&self) -> u64 {
        self.simple_people.as_ref().map_or(0, |b| {
            [&b.positions, &b.normals]
                .into_iter()
                .map(|t| {
                    if self
                        .actors
                        .first()
                        .is_some_and(|a| &a.position_frames == t || &a.normal_frames == t)
                    {
                        0
                    } else {
                        u64::from(t.width()) * u64::from(t.height()) * 16
                    }
                })
                .sum()
        })
    }
    pub fn retained_simple_people_cpu_bytes(&self) -> usize {
        self.simple_people
            .as_ref()
            .map_or(0, ReadySimplePeople::retained_cpu_bytes)
    }
    pub(crate) fn check_simple_people_source(&self) -> Result<()> {
        if let Some(b) = &self.simple_people
            && b.frame.status.visible > 0
        {
            b.check(self)?;
            ensure!(b.source.is_some(), "simple source profile not prepared");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    fn sample() -> BakedSample {
        BakedSample {
            rows: [0, 1, 2, 3],
            mix: [0.3, 0.4, 0.2, 1.],
        }
    }
    fn instance(id: CityActorId) -> Instance {
        Instance {
            id,
            frame: (glam::Mat4::from_translation(glam::vec3(3., 4., -7.))
                * glam::Mat4::from_rotation_y(0.7))
            .to_cols_array_2d(),
            sample: sample(),
            look: Look::from_hex([0x3b4a63, 0x23272e, 0xe3b99a, 0x2a1d15], false).unwrap(),
            figure_size: 1.,
        }
    }
    #[test]
    fn actual_bike_moto_vat_uses_same_figure_parts_and_source_look() {
        let b = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/figures.glb"),
        )
        .unwrap();
        let mut model = Model::decode(&b, true).unwrap();
        model.prepare_actions().unwrap();
        let parts = PreparedFigureParts::prepare(&model, &b).unwrap();
        let atlas = model.baked_actions().unwrap();
        let mut f = Frame::new(atlas.rows);
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let mut i = instance(lease.id());
        i.sample = model
            .action_sample(sop_world::models::ActionSample {
                clip: "bike",
                time: 0.37,
                from: Some("moto"),
                from_time: 0.13,
                weight: 0.2,
            })
            .unwrap();
        f.prepare(&[i]).unwrap();
        let p = f.packed[0];
        assert_eq!(p.sample.rows, i.sample.rows);
        assert_eq!(p.sample.mix, i.sample.mix);
        assert_eq!(&p.shirt[..3], &i.look.colors[0..3]);
        assert_eq!(&p.trousers[..3], &i.look.colors[3..6]);
        assert_eq!(&p.skin[..3], &i.look.colors[6..9]);
        assert_eq!(&p.hair[..3], &i.look.colors[9..12]);
        assert_eq!((p.skin[3], p.shirt[3]), (1., 0.));
        let original = glam::Mat4::from_cols_array_2d(&i.frame);
        let scaled = glam::Mat4::from_cols_array_2d(&p.model);
        // Literal source vatMaterial factor cancels the 1.35 simple matrix
        // scale once. Ground translation stays unscaled.
        let factor = (i.figure_size / scaled.x_axis.truncate().length()).min(1.);
        let (position, _) = atlas.sample_vertex(i.sample, 0).unwrap();
        let local = glam::Vec3::from_array(position);
        let world = scaled.transform_point3(local * factor);
        let expected = original.transform_point3(local * i.figure_size);
        assert!(world.abs_diff_eq(expected, 2e-6));
        assert_eq!(
            parts.parts().len() * 4 + MAX_INSTANCES * INSTANCE_BYTES,
            165_864
        );
    }
    #[test]
    fn repeated_full_frames_do_not_allocate_and_invalid_packets_preserve_last_payload() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_INSTANCES).unwrap();
        let leases: Vec<_> = (0..MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let mut input: Vec<_> = leases.iter().map(|l| instance(l.id())).collect();
        let mut f = Frame::new(10);
        let bytes = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            input.rotate_left(1);
            f.status = f.prepare(&input).unwrap();
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), bytes);
        let old = bytemuck::cast_slice::<_, u8>(&f.packed).to_vec();
        for edit in 0..7 {
            let mut bad = input[0];
            match edit {
                0 => bad.frame[0][0] = f32::NAN,
                1 => bad.frame[0][0] *= 2.,
                2 => bad.sample.mix[3] = 0.,
                3 => bad.sample.rows[0] = 10,
                4 => bad.sample.mix[0] = f32::NAN,
                5 => bad.look.colors[3] = -1.,
                _ => bad.figure_size = 0.,
            };
            assert!(f.prepare(&[bad]).is_err());
        }
        assert!(f.prepare(&[input[0], input[0]]).is_err());
        assert_eq!(bytemuck::cast_slice::<_, u8>(&f.packed), old);
        assert_eq!(f.status.visible, MAX_INSTANCES);
        let empty = f.prepare(&[]).unwrap();
        assert_eq!(empty.visible, 0);
        assert!(f.packed.is_empty());
    }
    #[test]
    fn source_part_sleeve_and_opaque_lambert_shader_layouts_validate() {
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
            let ty = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("SimplePerson"))
                .unwrap()
                .1;
            let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
                panic!("simple layout")
            };
            assert_eq!(*span, 160);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 64, 80, 96, 112, 128, 144]
            );
            assert!(code.contains("min(1.,p.skin.w/length(p.model[0].xyz))"));
            assert!(code.contains("select(p.skin.rgb,p.shirt.rgb,p.shirt.w>.5)"));
            assert!(code.contains("vec3(.02,.018,.016)"));
        }
        validate_limits(&wgpu::Limits::default()).unwrap();
        assert!(
            validate_limits(&wgpu::Limits {
                max_storage_buffer_binding_size: 160,
                ..Default::default()
            })
            .is_err()
        );
        assert_eq!(std::mem::offset_of!(Packed, skin), 96);
        assert_eq!(std::mem::offset_of!(Packed, hair), 144);
        fn compile_send(r: &Renderer, m: &Model, p: &PreparedFigureParts) {
            fn send(_: impl Send) {}
            send(r.prepare_simple_people(m, p));
        }
        let _ = compile_send;
    }
}
