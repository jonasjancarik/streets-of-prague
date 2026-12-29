//! Additive, retained same-model civilian instancing. Gameplay owns identity,
//! pose, appearance and visibility. No per-person GPU bindings or resources.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(ReadyCityAvatars; legacy, source, coarse, donors; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
#[cfg(target_arch = "wasm32")]
crate::antialiasing::visit::fields!(ReadyCityAvatars; legacy, source; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
use super::{AvatarAssets, MaterialDraw, Streams, vertex_layouts};
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{ReadySourceScene, SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
use sop_world::models::{
    ModelIdentity,
    avatar::{AvatarDrawPacket, AvatarSource, AvatarUniform, PreparedAvatar},
};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
#[path="police_source.rs"]
mod police_source;
#[path="police_poses.rs"]
mod police_poses;
pub use police_poses::{ReadyPolicePoseRoom,PolicePoseRoomBytes,PolicePoseRoomRequest};
#[cfg(not(target_arch="wasm32"))]
#[path="civilian_donors.rs"]
mod civilian_donors;
#[cfg(not(target_arch="wasm32"))]
pub use civilian_donors::{DonorInstance,donor_cpu_bytes,DONORS,CIVILIAN_ROOM,DONOR_UPDATE_CPU_BYTES};
#[cfg(not(target_arch="wasm32"))]
pub const DONOR_HEADER_BYTES:usize=13*size_of::<ReadyCityAvatars>();
/// The immutable sibling Vec reserves exactly DONORS-1 real owner headers.
/// Its inline optional legacy/Source/coarse fields participate in the SAME AA
/// visitor as the primary bank; nested sibling Vecs remain empty by construction.
#[cfg(not(target_arch="wasm32"))]
pub const DONOR_HEAP_PIPELINE_SLOTS:usize=(DONORS-1)*<ReadyCityAvatars as crate::antialiasing::visit::Visit>::STATIC_SLOTS;
pub const MAX_INSTANCES: usize = 8;
/// Internal dedicated Source role banks share the real City population ceiling.
/// The public ordinary/civilian constructor remains explicitly1..8.
const MAX_ROLE_INSTANCES: usize = 1024;
pub const PACKED_POSE_BYTES: usize = 5392;
/// Conservative cold transport quote; actual acknowledged bank contracts to its
/// Storage or lossless Uint prefix before its permanent Queue share is adopted.
pub fn packed_queue_ceiling(capacity:usize)->Result<usize>{ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity),"actual packed pose room");Ok(crate::road_pose::avatar::bytes(capacity))}
#[cfg(not(target_arch="wasm32"))]
type SharedPose=std::sync::Arc<crate::road_pose::Bank>;
#[cfg(target_arch="wasm32")]
type SharedPose=std::rc::Rc<crate::road_pose::Bank>;
const SHARED_POSE_CPU_BYTES:usize=size_of::<crate::road_pose::Bank>()+2*size_of::<usize>();
const _:()=assert!((2*size_of::<usize>()).is_multiple_of(std::mem::align_of::<crate::road_pose::Bank>()));
#[derive(Clone, Copy)]
pub struct Instance<'a> {
    pub id: CityActorId,
    pub packet: &'a AvatarDrawPacket,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    pose: AvatarUniform,
    control: [u32; 4],
}
const _: () = assert!(size_of::<Packed>() == PACKED_POSE_BYTES);
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub capacity: usize,
    pub visible: usize,
    pub phones: usize,
    /// Full generation-qualified IDs in current packed order; zero is unused.
    pub ids: [u64; MAX_INSTANCES],
}
#[derive(serde::Serialize)]
pub struct MedicalPeopleStatus<'a>{pub capacity:usize,pub visible:usize,pub ids:[Option<&'a[u64]>;2],pub buffers:u64,pub textures:u64,pub cpu:usize}
#[cfg(not(target_arch="wasm32"))]
#[derive(Clone,Copy)]
pub enum RoleFamily{Police,Medical,Fire,Refuse}
struct Frame {
    packed: Vec<Packed>,
    ids: Vec<u64>,
    identity_scratch: Vec<u64>,
    status: Status,
    #[cfg(not(target_arch="wasm32"))]
    simple: (usize,usize),
}
impl Frame {
    fn new(capacity: usize) -> Result<Self> {
        ensure!((1..=MAX_INSTANCES).contains(&capacity), "city avatar capacity must be 1..=8");
        Self::role(capacity)
    }
    fn role(capacity: usize) -> Result<Self> {
        ensure!(
            (1..=MAX_ROLE_INSTANCES).contains(&capacity),
            "role avatar capacity exceeds actual City population"
        );
        let frame=Self {
            packed: Vec::with_capacity(capacity),
            ids: Vec::with_capacity(capacity),
            identity_scratch: Vec::with_capacity(capacity),
            status: Status {
                capacity,
                ..Default::default()
            },
            #[cfg(not(target_arch="wasm32"))]
            simple:(0,0),
        };
        ensure!(frame.packed.capacity()==capacity&&frame.ids.capacity()==capacity&&frame.identity_scratch.capacity()==capacity,"actual paid role staging capacities");Ok(frame)
    }
    fn prepare(&mut self, source: &AvatarSource, instances: &[Instance<'_>]) -> Result<()> {
        self.prepare_iter(source,instances.iter().copied())
    }
    fn prepare_iter<'a>(&mut self,source:&AvatarSource,instances:impl ExactSizeIterator<Item=Instance<'a>>+Clone)->Result<()>{
        let count=instances.len();self.prepare_counted(source,instances,count)
    }
    fn prepare_counted<'a>(&mut self,source:&AvatarSource,instances:impl Iterator<Item=Instance<'a>>+Clone,count:usize)->Result<()>{
        ensure!(
            count <= self.status.capacity,
            "city avatar instance capacity exceeded"
        );
        // Validate everything before modifying the last drawable frame or writes.
        self.identity_scratch.clear();
        for instance in instances.clone() {
            ensure!(
                instance.packet.owns(source),
                "city avatar packet/model owner mismatch"
            );
            self.identity_scratch.push(instance.id.encoded());
        }
        self.identity_scratch.sort_unstable_by_key(|id|*id as u32);
        ensure!(self.identity_scratch.windows(2).all(|p|p[0]as u32!=p[1]as u32),"duplicate city avatar identity/generation slot");
        self.pack_validated(instances, count);
        Ok(())
    }
    fn pack_validated<'a>(&mut self, instances:impl Iterator<Item=Instance<'a>>, count:usize) {
        self.packed.clear();
        #[cfg(not(target_arch="wasm32"))]
        {self.simple=(0,0);}
        self.ids.clear();
        let mut status = Status {
            capacity: self.status.capacity,
            visible: count,
            ..Default::default()
        };
        for (i, instance) in instances.enumerate() {
            let visible = instance.packet.phone_visible();
            self.packed.push(Packed {
                pose: *instance.packet.uniform(),
                control: [u32::from(visible), 0, 0, 0],
            });
            status.phones += usize::from(visible);
            if i < MAX_INSTANCES { status.ids[i] = instance.id.encoded(); }
            self.ids.push(instance.id.encoded());
        }
        self.status = status;
    }
    // The full-pose draw count is intentionally separate from the
    // simplified batch. Observers need the union in publication order.
    fn picture_status(&self) -> Status {
        let mut status = self.status;
        status.visible = self.ids.len();
        let n = status.visible.min(MAX_INSTANCES);
        status.ids[..n].copy_from_slice(&self.ids[..n]);
        status
    }
    fn clear(&mut self) {
        self.packed.clear();
        #[cfg(not(target_arch="wasm32"))]
        {self.simple=(0,0);}
        self.ids.clear();
        self.status = Status {
            capacity: self.status.capacity,
            ..Default::default()
        };
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.packed.capacity() * size_of::<Packed>()
            + (self.ids.capacity()+self.identity_scratch.capacity())*size_of::<u64>()
    }
    #[cfg(not(target_arch="wasm32"))]
    fn payload(&self)->&[u8]{
        let all=bytemuck::cast_slice(&self.packed);
        #[cfg(not(target_arch="wasm32"))]
        if self.simple.1>0{return &all[..self.simple.0+self.simple.1*crate::simple_people::INSTANCE_BYTES];}
        all
    }
    #[cfg(not(target_arch="wasm32"))]
    fn validate_mixed<'a>(&mut self,source:&AvatarSource,full:impl Iterator<Item=Instance<'a>>+Clone,simple:impl Iterator<Item=crate::simple_people::Instance>+Clone,rows:u32)->Result<(usize,usize,usize,usize)>{
        let count=full.clone().count();let simple_count=simple.clone().count();
        let total=count.checked_add(simple_count).context("role complete picture overflow")?;
        ensure!(total<=self.status.capacity,"complete role full/simple picture exceeds paid room");
        let (offset,bytes)=mixed_extent(self.status.capacity,count,simple_count)?;
        self.identity_scratch.clear();
        for i in full.clone(){ensure!(i.packet.owns(source),"role detailed donor changed");self.identity_scratch.push(i.id.encoded());}
        for p in simple.clone(){crate::simple_people::validate(&p,rows)?;self.identity_scratch.push(p.id.encoded());}
        self.identity_scratch.sort_unstable_by_key(|id|*id as u32);
        ensure!(self.identity_scratch.windows(2).all(|p|p[0]as u32!=p[1]as u32),"duplicate full/simple role identity");
        Ok((count,simple_count,offset,bytes))
    }
    #[cfg(not(target_arch="wasm32"))]
    fn mixed<'a>(&mut self,source:&AvatarSource,full:impl Iterator<Item=Instance<'a>>+Clone,simple:impl Iterator<Item=crate::simple_people::Instance>+Clone,rows:u32)->Result<()>{
        let(count,simple_count,offset,bytes)=self.validate_mixed(source,full.clone(),simple.clone(),rows)?;
        // Every refusal above leaves the accepted drawable payload unchanged.
        self.pack_validated(full,count);
        if simple_count==0{return Ok(());}
        self.packed.resize(bytes.div_ceil(PACKED_POSE_BYTES),bytemuck::Zeroable::zeroed());
        let payload=bytemuck::cast_slice_mut::<Packed,u8>(&mut self.packed);
        for (i,p)in simple.enumerate(){let packed=crate::simple_people::pack_validated(&p);let at=offset+i*crate::simple_people::INSTANCE_BYTES;payload[at..at+crate::simple_people::INSTANCE_BYTES].copy_from_slice(bytemuck::bytes_of(&packed));self.ids.push(p.id.encoded());}
        self.simple=(offset,simple_count);Ok(())
    }
}
#[cfg(not(target_arch="wasm32"))]
fn mixed_extent(capacity:usize,full:usize,simple:usize)->Result<(usize,usize)>{
    ensure!(full.checked_add(simple).is_some_and(|n|n<=capacity),"actual role mixed capacity");
    let prefix=full.checked_mul(PACKED_POSE_BYTES).context("role full byte overflow")?;
    if simple==0{return Ok((prefix,prefix));}
    let offset=prefix.next_multiple_of(crate::simple_people::INSTANCE_BYTES);
    let bytes=offset.checked_add(simple*crate::simple_people::INSTANCE_BYTES).context("role coarse byte overflow")?;
    ensure!(bytes<=capacity*PACKED_POSE_BYTES,"role mixed payload exceeds same funded pose allocation");Ok((offset,bytes))
}
pub fn validate_limits(limits: &wgpu::Limits, capacity: usize) -> Result<()> {
    ensure!((1..=MAX_INSTANCES).contains(&capacity),"city avatar capacity must be 1..=8");
    validate_role_limits(limits,capacity)
}
fn validate_role_limits(limits: &wgpu::Limits, capacity: usize) -> Result<()> {
    ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity),"role avatar capacity exceeds actual City population");
    ensure!(
        limits.max_storage_buffers_per_shader_stage >= 1
            && limits.max_bind_groups >= 3
            && limits.max_storage_buffer_binding_size >= (capacity * PACKED_POSE_BYTES) as u64
            && limits.max_buffer_size >= (capacity * PACKED_POSE_BYTES) as u64
            && limits.max_inter_stage_shader_variables >= 7,
        "city avatar storage/varying limits unsupported"
    );
    Ok(())
}
fn police_member(source: &AvatarSource) -> Result<usize> {
    match source.choice.index() {
        10 => Ok(0),
        2 => Ok(1),
        _ => anyhow::bail!("actual Source police donor required"),
    }
}
/// Held by the native asset permit before these coordinator vectors allocate.
/// Texture collect+push may double its logical capacity; pixels/GPU stay in
/// their existing separate owners. No allocator/RSS measurement is claimed.
pub fn police_people_cpu_capacity_bytes(source: &PreparedAvatar) -> usize {
    size_of::<ReadyCityAvatars>()+SHARED_POSE_CPU_BYTES
        + MAX_INSTANCES * (size_of::<Packed>() + 2 * size_of::<u64>())
        + (source.source.draws.len() + 1) * size_of::<MaterialDraw>()
        + 2 * (source.textures.len() + 1) * size_of::<super::Image>()
}
/// Existing Source M013 civilian/rider bank, using the SAME role storage.
/// The old public ordinary1..8 constructor remains unchanged.
pub fn source_people_cpu_capacity_bytes(source:&PreparedAvatar,capacity:usize)->Result<usize>{
    ensure!(source.source.choice.index()==9&&(1..=48).contains(&capacity),"actual Source M013 draw capacity");
    role_cpu_capacity_bytes(source,capacity)
}
fn role_cpu_capacity_bytes(source:&PreparedAvatar,capacity:usize)->Result<usize>{
    ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity),"actual primary role picture capacity");
    Ok(size_of::<ReadyCityAvatars>()+SHARED_POSE_CPU_BYTES+capacity*(size_of::<Packed>()+2*size_of::<u64>())+(source.source.draws.len()+1)*size_of::<MaterialDraw>()+2*(source.textures.len()+1)*size_of::<super::Image>())
}
pub fn source_police_people_cpu_capacity_bytes(source:&PreparedAvatar,capacity:usize)->Result<usize>{
    police_source::member(&source.source)?;role_cpu_capacity_bytes(source,capacity)
}
pub fn source_people_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    source_people_cpu_capacity_bytes(source,capacity)?;role_gpu_bytes(source,limits,capacity)
}
/// Portable Source backing: same record bits, whole RGBA32Uint rows.
pub fn source_people_portable_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    source_people_cpu_capacity_bytes(source,capacity)?;
    portable_role_gpu_bytes(source,limits,capacity)
}
fn portable_role_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity),"actual primary portable role capacity");
    ensure!(limits.max_texture_dimension_2d>=256&&limits.max_sampled_textures_per_shader_stage>=3&&limits.max_inter_stage_shader_variables>=7,"Source M013 portable pose limits");
    let mut bytes=super::validate_source(source,limits)?;
    bytes.buffers-=5376;bytes.textures+=crate::road_pose::avatar::bytes(capacity)as u64;
    ensure!(bytes.total()<=super::MAX_AVATAR_GPU_BYTES as u64,"Source M013 portable family budget");Ok(bytes)
}
/// Same eight-pose role bank, authenticated actual police uniform and donor.
pub fn police_people_portable_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits)->Result<super::AvatarGpuBytes>{
    police_source::member(&source.source)?;
    portable_role_gpu_bytes(source,limits,MAX_INSTANCES)
}
/// Full Source caller prepays its actual role room. This is a storage bound,
/// not a new officer/primary actor count or a visibility selector.
pub fn source_police_people_portable_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    police_source::member(&source.source)?;portable_role_gpu_bytes(source,limits,capacity)
}
pub fn police_people_portable_pair_gpu_bytes(roles:[&PreparedAvatar;2],limits:&wgpu::Limits)->Result<super::AvatarGpuBytes>{
    ensure!(police_source::member(&roles[0].source)?==0&&police_source::member(&roles[1].source)?==1,"actual police donor pair/order");
    let mut total=super::AvatarGpuBytes{buffers:0,textures:0};
    for role in roles{let b=police_people_portable_gpu_bytes(role,limits)?;total.buffers+=b.buffers;total.textures+=b.textures;}
    ensure!(total.total()+size_of::<AvatarUniform>()as u64<=super::MAX_AVATAR_GPU_BYTES as u64,"complete portable police donor GPU reservation");
    Ok(total)
}
/// Both actual roles retain the former single-role64MiB GPU ceiling, including
/// one sequential preparation's temporary single-pose buffer.
pub fn police_people_pair_gpu_bytes(
    roles: [&PreparedAvatar; 2],
    limits: &wgpu::Limits,
) -> Result<super::AvatarGpuBytes> {
    ensure!(
        police_member(&roles[0].source)? == 0 && police_member(&roles[1].source)? == 1,
        "actual police donor pair/order"
    );
    let mut total = super::AvatarGpuBytes {
        buffers: 0,
        textures: 0,
    };
    for role in roles {
        police_member(&role.source)?;
        let bytes = gpu_bytes(role, limits, MAX_INSTANCES)?;
        total.buffers += bytes.buffers;
        total.textures += bytes.textures;
    }
    ensure!(
        total.total() + size_of::<AvatarUniform>() as u64 <= super::MAX_AVATAR_GPU_BYTES as u64,
        "complete police donor GPU reservation"
    );
    Ok(total)
}
pub fn gpu_bytes(
    source: &PreparedAvatar,
    limits: &wgpu::Limits,
    capacity: usize,
) -> Result<super::AvatarGpuBytes> {
    validate_limits(limits, capacity)?;
    role_gpu_bytes(source,limits,capacity)
}
fn role_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    validate_role_limits(limits,capacity)?;
    let mut bytes = super::validate_source(source, limits)?;
    bytes.buffers = bytes.buffers - 5376 + (capacity * PACKED_POSE_BYTES) as u64;
    ensure!(
        bytes.total() <= super::MAX_AVATAR_GPU_BYTES as u64,
        "city avatar GPU budget exceeded"
    );
    Ok(bytes)
}
/// Same actual admission used by preparation; no device or allocation needed.
pub fn medical_people_gpu_bytes(source:&PreparedAvatar,limits:&wgpu::Limits,capacity:usize)->Result<super::AvatarGpuBytes>{
    role_gpu_bytes(source,limits,capacity)
}
fn replace(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "city avatar shader contract moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
/// Cold, checked variant only. Foreground source/legacy shaders stay unchanged.
pub fn shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut s = match profile {
        None => include_str!("../../../../shaders/avatar.wgsl").to_owned(),
        Some(SourceProfile::BaseLightingNoPost) => source_shaders::shader(Family::Avatar)?,
        Some(SourceProfile::BaseLightingAtmosphereNoPost) => {
            source_shaders::atmosphere_shader(Family::Avatar)?
        }
    };
    replace(
        &mut s,
        "@group(1) @binding(0) var<uniform> pose:Pose;",
        "struct CityPose {pose:Pose,control:vec4<u32>};\n@group(1) @binding(0) var<storage,read> poses:array<CityPose>;",
    )?;
    let start = s
        .find("struct Output")
        .context("city avatar output missing")?;
    let end = start
        + s[start..]
            .find("};")
            .context("city avatar output end missing")?;
    let comma = if s[..end].trim_end().ends_with(',') {
        ""
    } else {
        ","
    };
    s.insert_str(
        end,
        &format!("{comma}@location(6) @interpolate(flat) person:u32"),
    );
    for entry in ["vs_body", "vs_phone"] {
        replace(
            &mut s,
            &format!("@vertex fn {entry}(in:Input)->Output {{"),
            &format!(
                "@vertex fn {entry}(in:Input,@builtin(instance_index) instance:u32)->Output {{\n let pose=poses[instance].pose;"
            ),
        )?;
    }
    let mut at = 0;
    for _ in 0..2 {
        let start = at
            + s[at..]
                .find("return Output(")
                .context("city avatar output constructor missing")?;
        let end = start
            + s[start..]
                .find(");")
                .context("city avatar constructor end missing")?;
        s.insert_str(end, ",instance");
        at = end + 11;
    }
    let depth = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        ",1."
    } else {
        ""
    };
    let early = format!(
        "let pose=poses[instance].pose;\n if(poses[instance].control.x==0u){{return Output(vec4(2.,2.,2.,1.),vec3(0.),vec3(0.,1.,0.),vec4(1.),vec2(0.),vec3(0.,1.,0.){depth},instance);}}"
    );
    replace(
        &mut s,
        "@vertex fn vs_phone(in:Input,@builtin(instance_index) instance:u32)->Output {\n let pose=poses[instance].pose;",
        &format!(
            "@vertex fn vs_phone(in:Input,@builtin(instance_index) instance:u32)->Output {{\n {early}"
        ),
    )?;
    replace(
        &mut s,
        "fn dyed(c:vec3<f32>,uv:vec2<f32>)->vec3<f32>{",
        "fn dyed(c:vec3<f32>,uv:vec2<f32>,top:vec4<f32>,bottom:vec4<f32>)->vec3<f32>{",
    )?;
    replace(
        &mut s,
        "let top=pose.body.top;let bottom=pose.body.bottom;",
        "",
    )?;
    replace(
        &mut s,
        "@fragment fn fs_body(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{",
        "@fragment fn fs_body(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{\n let pose=poses[in.person].pose;",
    )?;
    replace(
        &mut s,
        "dyed(diffuse.rgb,in.uv)",
        "dyed(diffuse.rgb,in.uv,pose.body.top,pose.body.bottom)",
    )?;
    s.push_str("\n@fragment fn fs_shadow(in:Output){let texel=textureSample(color_map,map_sampler,in.uv);let vertex=select(vec4(1.),in.color,material.flags.z>.5);if((material.base*texel*vertex).a<material.surface.z){discard;}}\n");
    Ok(s)
}
#[derive(Clone)]
pub(super) struct SceneOwner {
    token: Arc<()>,
    generation: u64,
    profile: SourceProfile,
    samples: u32,
}
impl SceneOwner {
    pub(super) fn new(scene: &ReadySourceScene) -> Self {
        Self {
            token: scene.city_token().clone(),
            generation: scene.generation(),
            profile: scene.profile(),
            samples: scene.sample_count(),
        }
    }
    pub(super) fn check(&self, scene: &ReadySourceScene) -> Result<()> {
        self.check_parts(
            scene.city_token(),
            scene.generation(),
            scene.profile(),
            scene.sample_count(),
        )
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn check_immutable(&self,scene:&ReadySourceScene)->Result<()>{ensure!(Arc::ptr_eq(&self.token,scene.city_token())&&self.generation==scene.generation()&&self.profile==scene.profile(),"immutable avatar Source owner/generation/profile mismatch");Ok(())}
    fn check_parts(
        &self,
        token: &Arc<()>,
        generation: u64,
        profile: SourceProfile,
        samples: u32,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.token, token)
                && self.generation == generation
                && self.profile == profile
                && self.samples == samples,
            "city avatar source scene/profile/generation mismatch"
        );
        Ok(())
    }
}
pub struct ReadyCityAvatars {
    owner: ModelIdentity,
    renderer: Arc<()>,
    scene: Option<SceneOwner>,
    body: Streams,
    phone: Streams,
    materials: Vec<MaterialDraw>,
    _textures: Vec<super::Image>,
    _sampler: wgpu::Sampler,
    texture_bytes: u64,
    pose: SharedPose,
    first_instance:u32,
    draw_instances:Option<u32>,
    draw_phones:Option<usize>,
    #[cfg(not(target_arch="wasm32"))]
    pose_dirty:std::sync::atomic::AtomicBool,
    #[cfg(not(target_arch="wasm32"))]
    donors:Vec<ReadyCityAvatars>,
    #[cfg(not(target_arch="wasm32"))]
    borrowed_pose:bool,
    bind: wgpu::BindGroup,
    legacy: [crate::sun_shadows::Pipeline; 2],
    source: Option<[crate::sun_shadows::Pipeline; 2]>,
    frame: Frame,
    #[cfg(not(target_arch="wasm32"))]
    coarse:Option<crate::simple_people::role::Role>,
    /// No single-player pose is allocated while preparing this bank.
    pub preparation_pose_overlap_bytes: u64,
    // Last: all bank, binding, frame and sibling resources drop first.
    #[cfg(not(target_arch="wasm32"))]
    pose_credit:Option<Arc<super::immutable::Resident>>,
}
impl ReadyCityAvatars {
    #[cfg(windows)]
    pub(crate) fn nr_bodies(&self) -> impl Iterator<Item = crate::dlss_nr::SkinBody<'_>> {
        // Donors draw disjoint ranges of the root's shared pose buffer.
        std::iter::once(self).chain(&self.donors).flat_map(move |bank| {
            let first = bank.first_instance as usize;
            let n = bank.draw_instances.unwrap_or(bank.frame.status.visible as u32) as usize;
            self.frame.ids.iter().zip(&self.frame.packed).skip(first).take(n)
                .map(move |(&id, p)| crate::dlss_nr::SkinBody {
                    id,
                    pose: &p.pose.body,
                    vertices: &bank.body.vertices,
                    indices: &bank.body.indices,
                })
        })
    }
    #[cfg(windows)]
    pub(crate) fn nr_roots(&self) -> impl Iterator<Item=crate::dlss_nr::Actor> {
        self.frame.ids.iter().zip(&self.frame.packed).map(|(&id, p)| {
            crate::dlss_nr::Actor::person(id, p.pose.body.model, 1.)
        })
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn borrows_figure_kit(&self)->bool{self.coarse.is_some()}
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn donor_streams(&self, source: &AvatarSource) -> Option<(&Streams, &[MaterialDraw])> {
        std::iter::once(self).chain(&self.donors).find(|d| d.owns(source)).map(|d| (&d.body, &d.materials[..]))
    }
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub fn queue_bytes(&self)->u64{self.pose.buffer_bytes()+self.pose.texture_bytes()}
    pub fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.owner)
    }
    pub fn status(&self) -> Status {
        self.frame.status
    }
    pub fn buffer_bytes(&self) -> u64 {
        #[cfg(not(target_arch="wasm32"))]
        let extra=self.donors.iter().map(Self::buffer_bytes).sum::<u64>();
        #[cfg(target_arch="wasm32")]
        let extra=0;
        self.body.bytes()+extra
            + self.phone.bytes()
            + if self.owns_pose(){self.pose.buffer_bytes()}else{0}
            + self.materials.iter().map(|m| m.uniform.size()).sum::<u64>()
    }
    pub fn texture_bytes(&self) -> u64 {
        #[cfg(not(target_arch="wasm32"))]
        let extra=self.donors.iter().map(Self::texture_bytes).sum::<u64>();
        #[cfg(target_arch="wasm32")]
        let extra=0;
        self.texture_bytes+extra+if self.owns_pose(){self.pose.texture_bytes()}else{0}
    }
    pub fn retained_bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes()
    }
    fn owns_pose(&self)->bool{#[cfg(not(target_arch="wasm32"))]{!self.borrowed_pose}#[cfg(target_arch="wasm32")]{true}}
    pub fn retained_cpu_bytes(&self) -> usize {
        #[cfg(not(target_arch="wasm32"))]
        let extra=self.donors.capacity()*size_of::<Self>()+self.donors.iter().map(|d|d.retained_cpu_bytes()-size_of::<Self>()).sum::<usize>();
        #[cfg(target_arch="wasm32")]
        let extra=0;
        size_of::<Self>()+extra+if self.owns_pose(){SHARED_POSE_CPU_BYTES}else{0} + self.frame.cpu_bytes() - size_of::<Frame>()
            + self.materials.capacity() * size_of::<MaterialDraw>()
            + self._textures.capacity() * size_of::<super::Image>()
    }
    fn check(&self, renderer: &Renderer) -> Result<()> {
        renderer.device_loss.check_owner(&renderer.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &renderer.hatch_owner),
            "city avatar renderer owner mismatch"
        );
        match (&self.scene, &renderer.source_scene) {
            (Some(owner), Some(scene)) => {
                renderer.check_source_owner(scene)?;
                owner.check(scene)?;
            }
            (None, None) => {}
            _ => anyhow::bail!("city avatar source profile changed; prepare bank again"),
        }
        #[cfg(not(target_arch="wasm32"))]
        if let Some(coarse)=&self.coarse{coarse.check(renderer)?;}
        #[cfg(not(target_arch="wasm32"))]
        for donor in &self.donors{donor.check(renderer)?;}
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
    ) {
        #[cfg(not(target_arch="wasm32"))]
        if self.frame.simple.1>0{self.coarse.as_ref().expect("validated same-bank role fallback").draw(pass,stats,source,false,false,(self.frame.simple.0/crate::simple_people::INSTANCE_BYTES)as u32..(self.frame.simple.0/crate::simple_people::INSTANCE_BYTES+self.frame.simple.1)as u32);}
        #[cfg(not(target_arch="wasm32"))]
        for donor in &self.donors{donor.draw(pass,stats,source);}
        let n = self.draw_instances.unwrap_or(self.frame.status.visible as u32);
        if n == 0 {
            return;
        }
        let pipelines = if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        };
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_pipeline(&pipelines[0]);
        let draw = |pass: &mut wgpu::RenderPass<'a>, streams: &'a Streams, m: &'a MaterialDraw| {
            pass.set_bind_group(2, &m.bind, &[]);
            pass.set_vertex_buffer(0, streams.vertices.slice(..));
            pass.set_vertex_buffer(1, streams.surface.slice(..));
            pass.set_index_buffer(streams.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(m.indices.clone(), 0, self.first_instance..self.first_instance+n);
        };
        for m in &self.materials[..self.materials.len() - 1] {
            draw(pass, &self.body, m);
            stats.actor_draws += 1;
            stats.city_avatar_draws += 1;
            stats.triangles += u64::from(m.indices.end - m.indices.start) * u64::from(n) / 3;
        }
        if self.draw_phones.unwrap_or(self.frame.status.phones) > 0 {
            pass.set_pipeline(&pipelines[1]);
            draw(pass, &self.phone, self.materials.last().unwrap());
            stats.actor_draws += 1;
            stats.city_avatar_draws += 1;
            // Hidden phone instances clip in the vertex stage; count submitted
            // triangles consistently with the other renderer diagnostics.
            stats.triangles += 12 * u64::from(n);
        }
        stats.city_avatar_instances += u64::from(n);
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        simple: bool,
    ) {
        #[cfg(target_arch="wasm32")]
        let _=simple;
        #[cfg(not(target_arch="wasm32"))]
        if self.frame.simple.1>0{self.coarse.as_ref().expect("validated same-bank role fallback").draw(pass,stats,source,true,simple,(self.frame.simple.0/crate::simple_people::INSTANCE_BYTES)as u32..(self.frame.simple.0/crate::simple_people::INSTANCE_BYTES+self.frame.simple.1)as u32);}
        #[cfg(not(target_arch="wasm32"))]
        for donor in &self.donors{donor.draw_sun_shadow(pass,stats,source,simple);}
        let n = self.draw_instances.unwrap_or(self.frame.status.visible as u32);
        if n == 0 {
            return;
        }
        let pipelines = if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        };
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[0]));
        let draw = |pass: &mut wgpu::RenderPass<'a>, streams: &'a Streams, m: &'a MaterialDraw| {
            pass.set_bind_group(2, &m.bind, &[]);
            pass.set_vertex_buffer(0, streams.vertices.slice(..));
            pass.set_vertex_buffer(1, streams.surface.slice(..));
            pass.set_index_buffer(streams.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(m.indices.clone(), 0, self.first_instance..self.first_instance+n);
        };
        for m in &self.materials[..self.materials.len() - 1] {
            draw(pass, &self.body, m);
            stats.actor_draws += 1;
            stats.city_avatar_draws += 1;
            stats.triangles += u64::from(m.indices.end - m.indices.start) * u64::from(n) / 3;
        }
        if self.draw_phones.unwrap_or(self.frame.status.phones) > 0 {
            pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[1]));
            draw(pass, &self.phone, self.materials.last().unwrap());
            stats.actor_draws += 1;
            stats.city_avatar_draws += 1;
            // Hidden phone instances clip in the vertex stage; count submitted
            // triangles consistently with the other renderer diagnostics.
            stats.triangles += 12 * u64::from(n);
        }
        stats.city_avatar_instances += u64::from(n);
    }
}
fn check_pose_room(mode: crate::road_pose::Mode, capacity: usize, buffer: u64, texture: u64) -> Result<()> {
    ensure!((1..=MAX_ROLE_INSTANCES).contains(&capacity), "invalid pose room");
    let expected = match mode {
        crate::road_pose::Mode::Storage => ((capacity * PACKED_POSE_BYTES) as u64, 0),
        crate::road_pose::Mode::UintTexture => (0, crate::road_pose::avatar::bytes(capacity) as u64),
    };
    ensure!((buffer, texture) == expected, "incomplete city pose allocation");
    Ok(())
}

fn pipelines(
    renderer: &Renderer,
    code: String,
    pose: &wgpu::BindGroupLayout,
    material: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    samples: u32,
) -> ([crate::sun_shadows::Pipeline; 2], Vec<impl Future<Output = Result<()>> + use<>>) {
    let mut layouts = vec![Some(&renderer.camera_layout), Some(pose), Some(material)];
    if let Some(shared) = shared {
        layouts.push(Some(shared));
    }
    let layout = renderer
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("retained instanced civilian layouts"),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
    let module = crate::portable_depth::create_with_quality(&renderer.device, wgpu::ShaderModuleDescriptor {
            label: Some("retained instanced civilian source variant"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        },renderer.shadow_quality());
    use crate::antialiasing::street_variants;
    street_variants::prepare(renderer, |slot| {
        let phone = slot == 1;
        crate::sun_shadows::Pipeline::new(&renderer.device,&wgpu::RenderPipelineDescriptor {
                label: Some("shared civilian body/phone instanced"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(if phone { "vs_phone" } else { "vs_body" }),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts().map(Some),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(if phone { "fs_phone" } else { "fs_body" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: if shared.is_some() {
                            SCENE_FORMAT
                        } else {
                            renderer.format
                        },
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: phone.then_some(wgpu::Face::Back),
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
    }, street_variants::pop)
}
impl Renderer {
    #[cfg(not(target_arch="wasm32"))]
    pub fn preflight_role_union(&mut self,family:RoleFamily,ids:impl Iterator<Item=CityActorId>)->Result<()>{
        let banks=match family{RoleFamily::Police=>&self.police_people,RoleFamily::Medical=>&self.medical_people,RoleFamily::Fire=>&self.fire_people,RoleFamily::Refuse=>&self.refuse_people};
        let first=banks[0].as_ref().context("actual role union bank absent")?;first.check(self)?;
        let banks=match family{RoleFamily::Police=>&mut self.police_people,RoleFamily::Medical=>&mut self.medical_people,RoleFamily::Fire=>&mut self.fire_people,RoleFamily::Refuse=>&mut self.refuse_people};
        let frame=&mut banks[0].as_mut().unwrap().frame;frame.identity_scratch.clear();
        for id in ids{ensure!(frame.identity_scratch.len()<frame.status.capacity,"actual complete role union room");frame.identity_scratch.push(id.encoded());}
        frame.identity_scratch.sort_unstable_by_key(|id|*id as u32);
        ensure!(frame.identity_scratch.windows(2).all(|p|p[0]as u32!=p[1]as u32),"duplicate Source role union identity/generation slot");Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn preflight_role_picture<'a>(&mut self,family:RoleFamily,member:usize,source:&AvatarSource,full:impl Iterator<Item=Instance<'a>>+Clone,simple:impl Iterator<Item=crate::simple_people::Instance>+Clone)->Result<()>{
        ensure!(member<2,"actual Source role member");
        let banks=match family{RoleFamily::Police=>&self.police_people,RoleFamily::Medical=>&self.medical_people,RoleFamily::Fire=>&self.fire_people,RoleFamily::Refuse=>&self.refuse_people};
        let p=banks[member].as_ref().context("same role bank absent")?;p.check(self)?;ensure!(p.owns(source),"same detailed role donor owner");
        let rows=if simple.clone().next().is_some(){p.coarse.as_ref().context("prepare genuine FigureKit before role bank")?.rows}else{p.coarse.as_ref().map_or(0,|p|p.rows)};
        let banks=match family{RoleFamily::Police=>&mut self.police_people,RoleFamily::Medical=>&mut self.medical_people,RoleFamily::Fire=>&mut self.fire_people,RoleFamily::Refuse=>&mut self.refuse_people};
        banks[member].as_mut().unwrap().frame.validate_mixed(source,full,simple,rows)?;Ok(())
    }
    /// Full and fallback representations of the SAME accepted role identity
    /// union. Geometry/VAT are immutable aliases; the existing role upload loan
    /// covers the complete mixed payload, including the <=144B prefix padding.
    #[cfg(not(target_arch="wasm32"))]
    pub fn update_role_picture<'a>(&mut self,family:RoleFamily,member:usize,source:&AvatarSource,full:impl Iterator<Item=Instance<'a>>+Clone,simple:impl Iterator<Item=crate::simple_people::Instance>+Clone)->Result<()>{
        ensure!(member<2,"actual Source role member");
        let banks=match family{RoleFamily::Police=>&self.police_people,RoleFamily::Medical=>&self.medical_people,RoleFamily::Fire=>&self.fire_people,RoleFamily::Refuse=>&self.refuse_people};
        let p=banks[member].as_ref().context("same role bank absent")?;p.check(self)?;ensure!(p.owns(source),"same detailed role donor owner");
        let rows=if simple.clone().next().is_some(){p.coarse.as_ref().context("prepare genuine FigureKit before role bank")?.rows}else{p.coarse.as_ref().map_or(0,|p|p.rows)};
        let banks=match family{RoleFamily::Police=>&mut self.police_people,RoleFamily::Medical=>&mut self.medical_people,RoleFamily::Fire=>&mut self.fire_people,RoleFamily::Refuse=>&mut self.refuse_people};
        let p=banks[member].as_mut().unwrap();p.frame.mixed(source,full,simple,rows)?;
        let bytes=p.frame.payload();if !bytes.is_empty(){let writes=p.pose.write(&self.queue,bytes);if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}Ok(())
    }
    /// Cold AFTER SourceScene installation (or legacy-only when no scene).
    /// The retained CPU source/controller stay host-owned for loss recovery.
    pub async fn prepare_city_avatars(
        &self,
        source: &PreparedAvatar,
        capacity: u8,
    ) -> Result<ReadyCityAvatars> {
        ensure!((1..=MAX_INSTANCES).contains(&usize::from(capacity)),"city avatar capacity must be 1..=8");
        self.prepare_role_avatars(source,usize::from(capacity)).await
    }
    pub async fn prepare_source_civilian_people(&self,source:&PreparedAvatar,capacity:usize)->Result<ReadyCityAvatars>{
        let mode=crate::road_pose::Mode::for_renderer(self);
        if mode==crate::road_pose::Mode::Storage{source_people_gpu_bytes(source,&self.device.limits(),capacity)?;}else{source_people_portable_gpu_bytes(source,&self.device.limits(),capacity)?;}
        self.prepare_role_avatars_mode(source,capacity,mode).await
    }
    pub(crate) async fn prepare_role_avatars(&self,source:&PreparedAvatar,capacity:usize)->Result<ReadyCityAvatars>{
        self.prepare_role_avatars_mode(source,capacity,crate::road_pose::Mode::Storage).await
    }
    async fn prepare_role_avatars_mode(&self,source:&PreparedAvatar,capacity:usize,mode:crate::road_pose::Mode)->Result<ReadyCityAvatars>{self.prepare_role_avatars_mode_inner(source,capacity,mode,true).await}
    async fn prepare_role_avatars_mode_inner(&self,source:&PreparedAvatar,capacity:usize,mode:crate::road_pose::Mode,role_fallback:bool)->Result<ReadyCityAvatars>{
        #[cfg(target_arch="wasm32")] let _=role_fallback;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let bytes = if mode==crate::road_pose::Mode::Storage{role_gpu_bytes(source,&self.device.limits(),capacity)?}else if source.source.choice.index()==9{source_people_portable_gpu_bytes(source,&self.device.limits(),capacity)?}else{
            portable_role_gpu_bytes(source,&self.device.limits(),capacity)?
        };
        let frame = if capacity <= MAX_INSTANCES { Frame::new(capacity)? } else { Frame::role(capacity)? };
        let scene = self.source_scene.as_ref().map(SceneOwner::new);
        if let Some(scene) = &self.source_scene {
            self.check_source_owner(scene)?;
        }
        let shared_layout = if let Some(scene) = &scene {
            let light = self
                .shared_lighting
                .as_ref()
                .context("city avatar shared lighting missing")?;
            Some(
                if scene.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("city avatar atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        let inputs = self.check_avatar_inputs(source)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let AvatarAssets {
            body, phone, materials, material_layout, textures: _textures,
            sampler: _sampler, texture_bytes,
        } = self.avatar_assets(source, None, inputs)?;
        let owner = source.source.identity();
        let renderer = self.hatch_owner.clone();
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("shared civilian pose storage"),
                entries: &[{let mut entry=mode.entry(0,PACKED_POSE_BYTES as u64);entry.visibility=wgpu::ShaderStages::VERTEX_FRAGMENT;entry}],
            });
        let pose = if mode==crate::road_pose::Mode::UintTexture{crate::road_pose::Bank::new(&self.device,"retained Source M013 Uint poses",crate::road_pose::avatar::bytes(capacity)as u64,mode)?}else{
        crate::road_pose::Bank::from_storage(self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("retained civilian pose bank"),
                contents: &vec![0u8; capacity * PACKED_POSE_BYTES],
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            }))
        };
        check_pose_room(mode, capacity, pose.buffer_bytes(), pose.texture_bytes())?;
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one retained civilian pose bind"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pose.binding(),
            }],
        });
        // The shader uses a runtime array. Its minimum is one CityPose, independent
        // of the funded room. Keep every model's actual pose and materials separate.
        #[cfg(not(target_arch="wasm32"))]
        let siblings = || self.police_people.iter().chain(&self.medical_people)
            .chain(&self.fire_people).chain(&self.refuse_people).flatten()
            .chain(self.city_avatars.iter()).filter(|role| {
                role.owns_pose()
                    && (role.pose.buffer_bytes() != 0) == (mode == crate::road_pose::Mode::Storage)
                    && role.check(self).is_ok()
            });
        #[cfg(not(target_arch="wasm32"))]
        let sibling = siblings().next();
        #[cfg(target_arch="wasm32")]
        let sibling: Option<&ReadyCityAvatars> = None;
        let (legacy, source_pipelines, legacy_worker, source_worker) = if let Some(role) = sibling {
            (role.legacy.clone(), role.source.clone(), Vec::new(), Vec::new())
        } else {
            let legacy_code = crate::road_pose::avatar::shader(shader(None)?,mode)?;
            let source_code = scene
                .as_ref()
                .map(|s| crate::road_pose::avatar::shader(shader(Some(s.profile))?,mode))
                .transpose()?;
            let (legacy, legacy_worker) = pipelines(self, legacy_code, &pose_layout, &material_layout, None, 1);
            let (source_pipelines, source_worker) = if let (Some(code), Some(scene)) = (source_code, scene.as_ref()) {
                let (bank, worker) = pipelines(self, code, &pose_layout, &material_layout, shared_layout, scene.samples);
                (Some(bank), worker)
            } else {
                (None, Vec::new())
            };
            (legacy, source_pipelines, legacy_worker, source_worker)
        };
        #[cfg(not(target_arch="wasm32"))]
        let coarse = if role_fallback && source.source.choice.index() != 9 {
            match siblings().find_map(|role| role.coarse.as_ref()) {
                Some(role) => Some(role.for_pose(self, &pose)),
                None => crate::simple_people::role::Role::new(self, &pose, mode)?,
            }
        } else { None };
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(30)),
            })
            .context("bounded city avatar preparation wait")?;
        let validation = validation.await;
        let oom = oom.await;
        for result in [legacy_worker, source_worker].into_iter().flatten() {
            result.await?;
        }
        if let Some(error) = validation.or(oom) {
            anyhow::bail!("city avatar GPU preparation: {error}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadyCityAvatars {
            first_instance:0,
            draw_instances:None,
            draw_phones:None,
            #[cfg(not(target_arch="wasm32"))]
            pose_dirty:std::sync::atomic::AtomicBool::new(false),
            #[cfg(not(target_arch="wasm32"))]
            donors:Vec::new(),
            #[cfg(not(target_arch="wasm32"))]
            borrowed_pose:false,
            owner,
            renderer,
            scene,
            body,
            phone,
            materials,
            _textures,
            _sampler,
            texture_bytes,
            pose:SharedPose::new(pose),
            bind,
            legacy,
            source: source_pipelines,
            frame,
            #[cfg(not(target_arch="wasm32"))]
            coarse,
            preparation_pose_overlap_bytes: 0,
            #[cfg(not(target_arch="wasm32"))]
            pose_credit:None,
        };
        ensure!(
            ready.retained_bytes() <= super::MAX_AVATAR_GPU_BYTES as u64,
            "city avatar GPU budget exceeded"
        );
        debug_assert!(ready.buffer_bytes()<=bytes.buffers);
        debug_assert!(ready.texture_bytes()<=bytes.textures);
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_city_avatars(
        &mut self,
        ready: ReadyCityAvatars,
        source: &AvatarSource,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(
            ready.owns(source),
            "city avatar install model owner mismatch"
        );
        self.city_avatars = Some(ready);
        Ok(())
    }
    pub fn update_city_avatars(
        &mut self,
        source: &AvatarSource,
        instances: &[Instance<'_>],
    ) -> Result<()> {
        let ready = self
            .city_avatars
            .as_ref()
            .context("city avatars not prepared")?;
        ready.check(self)?;
        #[cfg(not(target_arch="wasm32"))]
        ensure!(ready.donors.is_empty(),"complete donor bank requires its complete actual donor picture");
        self.publish_original_city_frame(source, instances)
    }

    /// During fresh catalogue construction, installed siblings have no draw
    /// range yet. Only the accepted root may publish into the shared pose bank.
    /// A complete or previously published multi-model bank must use its own path.
    #[cfg(not(target_arch="wasm32"))]
    pub fn update_warming_city_avatars(
        &mut self,
        source: &AvatarSource,
        instances: &[Instance<'_>],
    ) -> Result<()> {
        let root = self.city_avatars.as_ref().context("city avatars not prepared")?;
        root.check(self)?;
        ensure!(
            root.donors.len() < DONORS - 1 && root.first_instance == 0
                && root.draw_instances.is_none() && root.draw_phones.is_none()
                && root.donors.iter().all(|donor| {
                    donor.borrowed_pose && Arc::ptr_eq(&root.pose, &donor.pose)
                        && donor.first_instance == 0 && donor.draw_instances == Some(0)
                        && donor.draw_phones.unwrap_or(0) == 0 && donor.frame.status.visible == 0
                        && donor.frame.status.phones == 0 && donor.donors.is_empty()
                }),
            "warming civilian publication requires inactive shared-pose siblings"
        );
        self.publish_original_city_frame(source, instances)
    }

    fn publish_original_city_frame(
        &mut self,
        source: &AvatarSource,
        instances: &[Instance<'_>],
    ) -> Result<()> {
        let ready = self.city_avatars.as_ref().context("city avatars not prepared")?;
        ensure!(
            ready.owns(source),
            "city avatar update model owner mismatch"
        );
        #[cfg(not(target_arch="wasm32"))]
        let staged=self.has_source_people_queue();
        let ready = self.city_avatars.as_mut().unwrap();
        ready.frame.prepare(source, instances)?;
        #[cfg(not(target_arch="wasm32"))]
        if staged{
            ready.pose_dirty.store(true,std::sync::atomic::Ordering::Release);
            self.mark_source_people_dirty();return Ok(());
        }
        if !ready.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&ready.frame.packed);
            let writes=ready.pose.write(&self.queue,bytes);
            if self.profiling {
                let mut uploads = self.uploads.lock().unwrap();
                uploads.0 += bytes.len() as u64;
                uploads.1 += writes;
            }
        }
        Ok(())
    }
    pub fn clear_city_avatars(&mut self) {
        if let Some(ready) = &mut self.city_avatars {
            ready.frame.clear();ready.draw_instances=ready.draw_instances.map(|_|0);ready.draw_phones=ready.draw_phones.map(|_|0);
            #[cfg(not(target_arch="wasm32"))]
            for donor in &mut ready.donors{donor.frame.clear();donor.draw_instances=Some(0);donor.draw_phones=Some(0);donor.first_instance=0;}
        }
    }
    pub(crate) fn check_city_avatars_source(&self) -> Result<()> {
        if let Some(ready) = &self.city_avatars {
            ready.check(self)?;
            ensure!(
                ready.source.is_some(),
                "city avatar bank requires source-profile preparation"
            );
        }
        Ok(())
    }
    pub fn city_avatars_ready_for(&self,source:&AvatarSource)->bool{self.city_avatars.as_ref().is_some_and(|r|r.check(self).is_ok()&&r.owns(source))}
    pub fn city_avatars_ready(&self) -> bool {
        self.city_avatars
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok())
    }
    /// All current detailed civilian identities in packed draw order.
    /// Status.ids is only a prefix for larger donor cohorts.
    pub fn city_avatar_ids(&self) -> &[u64] {
        self.city_avatars.as_ref().map_or(&[], |bank| bank.frame.ids.as_slice())
    }
    pub fn city_avatar_status(&self) -> Status {
        self.city_avatars
            .as_ref()
            .map_or_else(Status::default, ReadyCityAvatars::status)
    }
    pub fn retained_city_avatar_buffer_bytes(&self) -> u64 {
        self.city_avatars
            .as_ref()
            .map_or(0, ReadyCityAvatars::buffer_bytes)
    }
    pub fn retained_city_avatar_texture_bytes(&self) -> u64 {
        self.city_avatars
            .as_ref()
            .map_or(0, ReadyCityAvatars::texture_bytes)
    }
    pub fn retained_city_avatar_bytes(&self) -> u64 {
        self.retained_city_avatar_buffer_bytes() + self.retained_city_avatar_texture_bytes()
    }
    pub fn retained_city_avatar_cpu_bytes(&self) -> usize {
        self.city_avatars
            .as_ref()
            .map_or(0, ReadyCityAvatars::retained_cpu_bytes)
    }
    pub fn police_people_budget(&self,roles:[&PreparedAvatar;2])->Result<super::AvatarGpuBytes>{
        if crate::road_pose::Mode::for_renderer(self)==crate::road_pose::Mode::Storage{police_people_pair_gpu_bytes(roles,&self.device.limits())}else{police_people_portable_pair_gpu_bytes(roles,&self.device.limits())}
    }
    pub fn source_police_people_gpu_bytes(&self,source:&PreparedAvatar,capacity:usize)->Result<super::AvatarGpuBytes>{
        source_police_people_cpu_capacity_bytes(source,capacity)?;self.source_role_picture_gpu_bytes(source,capacity)
    }
    pub fn source_role_picture_gpu_bytes(&self,source:&PreparedAvatar,capacity:usize)->Result<super::AvatarGpuBytes>{
        let bytes=if crate::road_pose::Mode::for_renderer(self)==crate::road_pose::Mode::Storage{role_gpu_bytes(source,&self.device.limits(),capacity)?}else{portable_role_gpu_bytes(source,&self.device.limits(),capacity)?};
        #[cfg(not(target_arch="wasm32"))]
        let bytes={let (buffers,textures)=self.avatar_immutable_bytes(source)?;super::AvatarGpuBytes{buffers:bytes.buffers.checked_sub(buffers).context("actual immutable mesh quote")?,textures:bytes.textures.checked_sub(textures).context("actual immutable image quote")?}};
        Ok(bytes)
    }
    /// Full generation-qualified picture IDs; the historical eight-ID Status
    /// remains a compatibility view and is never the full-Source authority.
    pub fn source_police_people_status(&self)->Option<MedicalPeopleStatus<'_>>{
        if self.police_people.iter().all(Option::is_none){return None;}
        Some(MedicalPeopleStatus{
            capacity:self.police_people.iter().flatten().map(|p|p.frame.status.capacity).sum(),
            visible:self.police_people.iter().flatten().map(|p|p.frame.ids.len()).sum(),
            ids:std::array::from_fn(|i|self.police_people[i].as_ref().map(|p|p.frame.ids.as_slice())),
            buffers:self.police_people.iter().flatten().map(ReadyCityAvatars::buffer_bytes).sum(),
            textures:self.police_people.iter().flatten().map(ReadyCityAvatars::texture_bytes).sum(),
            cpu:self.police_people.iter().flatten().map(ReadyCityAvatars::retained_cpu_bytes).sum(),
        })
    }
    /// Actual Source police donors selected by the officer's ordinal.
    pub async fn prepare_police_people(&self, source: &PreparedAvatar) -> Result<ReadyCityAvatars> {
        police_source::member(&source.source)?;
        self.prepare_role_avatars_mode(source,MAX_INSTANCES,crate::road_pose::Mode::for_renderer(self)).await
    }
    /// Full Source preparation uses the SAME authenticated role slots/assets.
    /// Old Native eight-person preparation and update APIs keep their contract.
    pub async fn prepare_source_police_people(&self,source:&PreparedAvatar,capacity:usize)->Result<ReadyCityAvatars>{
        source_police_people_cpu_capacity_bytes(source,capacity)?;
        self.prepare_role_avatars_mode(source,capacity,crate::road_pose::Mode::for_renderer(self)).await
    }
    pub fn install_police_people(
        &mut self,
        ready: ReadyCityAvatars,
        source: &AvatarSource,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(
            ready.owns(source),
            "police person install model owner mismatch"
        );
        self.police_people[police_member(source)?] = Some(ready);
        Ok(())
    }
    pub fn update_police_people(
        &mut self,
        source: &AvatarSource,
        instances: &[Instance<'_>],
    ) -> Result<()> {
        self.update_police_people_mode(source,instances,MAX_INSTANCES)
    }
    pub fn update_source_police_people(&mut self,source:&AvatarSource,instances:&[Instance<'_>])->Result<()>{
        self.update_police_people_mode(source,instances,MAX_ROLE_INSTANCES)
    }
    /// Borrow the SAME retained Source packets, selecting their actual uniform
    /// role without allocating another reference table or copying palettes.
    pub fn update_source_police_packets(&mut self,source:&AvatarSource,input:&[(usize,CityActorId,AvatarDrawPacket)])->Result<()>{
        let role=police_member(source)?;
        let instances=input.iter().filter(move |(member,_,_)|*member==role).map(|(_,id,packet)|Instance{id:*id,packet});
        let count=instances.clone().count();
        self.update_police_people_iter(source,instances,count,MAX_ROLE_INSTANCES)
    }
    fn update_police_people_mode(&mut self,source:&AvatarSource,instances:&[Instance<'_>],maximum:usize)->Result<()>{
        self.update_police_people_iter(source,instances.iter().copied(),instances.len(),maximum)
    }
    fn update_police_people_iter<'a>(&mut self,source:&AvatarSource,instances:impl Iterator<Item=Instance<'a>>+Clone,count:usize,maximum:usize)->Result<()>{
        let member = police_member(source)?;
        let other = self.police_people[1 - member]
            .as_ref()
            .map_or(0, |p| p.frame.status.visible);
        ensure!(
            count + other <= maximum,
            "combined actual police person capacity"
        );
        self.police_people[member]
            .as_ref()
            .context("police persons not prepared")?
            .check(self)?;
        let ready = self.police_people[member].as_mut().unwrap();
        ensure!(
            ready.owns(source),
            "police person update model owner mismatch"
        );
        ready.frame.prepare_counted(source, instances,count)?;
        if !self.stage_service_poses() {
            self.write_officer_pose(member);
        }
        Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn flush_source_officers(&self) -> bool {
        let mut wrote = false;
        for member in 0..self.police_people.len() {
            wrote |= self.write_officer_pose(member);
        }
        wrote
    }
    fn write_officer_pose(&self, member: usize) -> bool {
        let Some(ready) = &self.police_people[member] else { return false };
        if !ready.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&ready.frame.packed);
            let writes=ready.pose.write(&self.queue,bytes);
            if self.profiling {
                let mut uploads = self.uploads.lock().unwrap();
                uploads.0 += bytes.len() as u64;
                uploads.1 += writes;
            }
            return true;
        }
        false
    }
    pub fn clear_police_people(&mut self) {
        for ready in self.police_people.iter_mut().flatten() {
            ready.frame.clear();
        }
    }
    pub(crate) fn check_police_people_source(&self) -> Result<()> {
        for ready in self.police_people.iter().flatten() {
            ready.check(self)?;
            ensure!(
                ready.source.is_some(),
                "police person bank requires source-profile preparation"
            );
        }
        Ok(())
    }
    pub fn police_people_ready_for(&self, source: &AvatarSource) -> bool {
        police_member(source)
            .ok()
            .and_then(|member| self.police_people[member].as_ref())
            .is_some_and(|r| r.check(self).is_ok() && r.owns(source))
    }
    pub fn source_police_people_ready_for(&self,source:&AvatarSource,capacity:usize)->bool{
        police_member(source).ok().and_then(|member|self.police_people[member].as_ref())
            .is_some_and(|r|r.check(self).is_ok()&&r.owns(source)&&r.frame.status.capacity==capacity)
    }
    /// Complete retained room may exceed a later smaller Source obligation.
    pub fn source_police_people_has_room(&self,source:&AvatarSource,capacity:usize)->bool{
        (1..=MAX_ROLE_INSTANCES).contains(&capacity)&&police_member(source).ok().and_then(|member|self.police_people[member].as_ref())
            .is_some_and(|r|r.check(self).is_ok()&&r.owns(source)&&r.frame.status.capacity>=capacity)
    }
    pub fn police_people_ready(&self) -> bool {
        self.police_people
            .iter()
            .all(|p| p.as_ref().is_some_and(|r| r.check(self).is_ok()))
    }
    pub fn police_person_roles(&self) -> [Status; 2] {
        std::array::from_fn(|i| {
            self.police_people[i]
                .as_ref()
                .map_or_else(Status::default, |p| p.frame.picture_status())
        })
    }
    pub fn police_person_status(&self) -> Status {
        let mut status = Status::default();
        for role in self.police_person_roles() {
            status.capacity = status.capacity.max(role.capacity);
            let start = status.visible.min(MAX_INSTANCES);
            let n = role.visible.min(MAX_INSTANCES - start);
            status.ids[start..start + n].copy_from_slice(&role.ids[..n]);
            status.visible += role.visible;
            status.phones += role.phones;
        }
        status
    }
    pub fn retained_police_person_buffer_bytes(&self) -> u64 {
        self.police_people
            .iter()
            .flatten()
            .map(ReadyCityAvatars::buffer_bytes)
            .sum()
    }
    pub fn retained_police_person_texture_bytes(&self) -> u64 {
        self.police_people
            .iter()
            .flatten()
            .map(ReadyCityAvatars::texture_bytes)
            .sum()
    }
    pub fn retained_police_person_bytes(&self) -> u64 {
        self.retained_police_person_buffer_bytes() + self.retained_police_person_texture_bytes()
    }
    pub fn retained_police_person_cpu_bytes(&self) -> usize {
        self.police_people
            .iter()
            .flatten()
            .map(ReadyCityAvatars::retained_cpu_bytes)
            .sum()
    }
    pub async fn prepare_medical_people(&self,source:&PreparedAvatar,city_capacity:usize)->Result<ReadyCityAvatars>{
        ensure!(self.source_scene.is_some(),"medical role requires actual Source scene");
        self.prepare_role_avatars(source,city_capacity).await
    }
    pub fn install_medical_people(&mut self,member:usize,ready:ReadyCityAvatars,source:&AvatarSource)->Result<()> {
        ready.check(self)?;ensure!(ready.owns(source),"medical person model owner");
        ensure!(member<2,"actual Source medic member");self.medical_people[member]=Some(ready);Ok(())
    }
    pub fn medical_people_ready(&self,member:usize,source:&AvatarSource,city_capacity:usize)->bool {
        self.medical_people.get(member).and_then(Option::as_ref).is_some_and(|p|p.check(self).is_ok()&&p.owns(source)&&p.frame.status.capacity==city_capacity)
    }
    pub fn update_medical_people(&mut self,member:usize,source:&AvatarSource,input:&[Instance<'_>])->Result<()> {
        let p=self.medical_people.get(member).and_then(Option::as_ref).context("actual medical role not installed")?;
        p.check(self)?;ensure!(p.owns(source),"medical person update model owner");
        let p=self.medical_people[member].as_mut().unwrap();p.frame.prepare(source,input)?;
        if !p.frame.packed.is_empty(){let bytes=bytemuck::cast_slice(&p.frame.packed);let writes=p.pose.write(&self.queue,bytes);
            if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}
        Ok(())
    }
    pub fn update_medical_packets(&mut self,member:usize,source:&AvatarSource,input:&[(CityActorId,AvatarDrawPacket)])->Result<()>{
        let p=self.medical_people.get(member).and_then(Option::as_ref).context("actual medical role not installed")?;p.check(self)?;ensure!(p.owns(source),"medical person packet model owner");
        let p=self.medical_people[member].as_mut().unwrap();p.frame.prepare_iter(source,input.iter().map(|(id,packet)|Instance{id:*id,packet}))?;
        if !p.frame.packed.is_empty(){let bytes=bytemuck::cast_slice(&p.frame.packed);let writes=p.pose.write(&self.queue,bytes);if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}Ok(())
    }
    pub fn clear_medical_people(&mut self){for p in self.medical_people.iter_mut().flatten(){p.frame.clear();}}
    pub(crate) fn check_medical_people_source(&self)->Result<()>{for p in self.medical_people.iter().flatten(){p.check(self)?;ensure!(p.source.is_some(),"medical role Source profile");}Ok(())}
    pub fn medical_people_status(&self)->Option<MedicalPeopleStatus<'_>>{
        if self.medical_people.iter().all(Option::is_none){return None;}
        Some(MedicalPeopleStatus{
            capacity:self.medical_people.iter().flatten().map(|p|p.frame.status.capacity).max().unwrap_or(0),
            visible:self.medical_people.iter().flatten().map(|p|p.frame.ids.len()).sum(),
            ids:std::array::from_fn(|i|self.medical_people[i].as_ref().map(|p|p.frame.ids.as_slice())),
            buffers:self.medical_people.iter().flatten().map(ReadyCityAvatars::buffer_bytes).sum(),
            textures:self.medical_people.iter().flatten().map(ReadyCityAvatars::texture_bytes).sum(),
            cpu:self.medical_people.iter().flatten().map(ReadyCityAvatars::retained_cpu_bytes).sum(),
        })
    }
    pub async fn prepare_refuse_people(&self,source:&PreparedAvatar,city_capacity:usize)->Result<ReadyCityAvatars>{
        ensure!(self.source_scene.is_some(),"refuse role requires actual Source scene");
        self.prepare_role_avatars(source,city_capacity).await
    }
    pub fn install_refuse_people(&mut self,member:usize,ready:ReadyCityAvatars,source:&AvatarSource)->Result<()> {
        ready.check(self)?;ensure!(ready.owns(source),"refuse person model owner");
        ensure!(member<2,"actual Source dustman member");self.refuse_people[member]=Some(ready);Ok(())
    }
    pub fn refuse_people_ready(&self,member:usize,source:&AvatarSource,city_capacity:usize)->bool {
        self.refuse_people.get(member).and_then(Option::as_ref).is_some_and(|p|p.check(self).is_ok()&&p.owns(source)&&p.frame.status.capacity==city_capacity)
    }
    pub fn update_refuse_packets(&mut self,member:usize,source:&AvatarSource,input:&[(CityActorId,AvatarDrawPacket)])->Result<()>{
        let p=self.refuse_people.get(member).and_then(Option::as_ref).context("actual refuse role not installed")?;p.check(self)?;ensure!(p.owns(source),"refuse person packet model owner");
        let p=self.refuse_people[member].as_mut().unwrap();p.frame.prepare_iter(source,input.iter().map(|(id,packet)|Instance{id:*id,packet}))?;
        if !p.frame.packed.is_empty(){let bytes=bytemuck::cast_slice(&p.frame.packed);let writes=p.pose.write(&self.queue,bytes);if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}Ok(())
    }
    pub fn clear_refuse_people(&mut self){for p in self.refuse_people.iter_mut().flatten(){p.frame.clear();}}
    pub(crate) fn check_refuse_people_source(&self)->Result<()>{for p in self.refuse_people.iter().flatten(){p.check(self)?;ensure!(p.source.is_some(),"refuse role Source profile");}Ok(())}
    pub fn refuse_people_status(&self)->Option<MedicalPeopleStatus<'_>>{
        if self.refuse_people.iter().all(Option::is_none){return None;}
        Some(MedicalPeopleStatus{
            capacity:self.refuse_people.iter().flatten().map(|p|p.frame.status.capacity).max().unwrap_or(0),
            visible:self.refuse_people.iter().flatten().map(|p|p.frame.ids.len()).sum(),
            ids:std::array::from_fn(|i|self.refuse_people[i].as_ref().map(|p|p.frame.ids.as_slice())),
            buffers:self.refuse_people.iter().flatten().map(ReadyCityAvatars::buffer_bytes).sum(),
            textures:self.refuse_people.iter().flatten().map(ReadyCityAvatars::texture_bytes).sum(),
            cpu:self.refuse_people.iter().flatten().map(ReadyCityAvatars::retained_cpu_bytes).sum(),
        })
    }
    pub async fn prepare_fire_people(&self,source:&PreparedAvatar,city_capacity:usize)->Result<ReadyCityAvatars>{
        ensure!(self.source_scene.is_some(),"fire role requires actual Source scene");
        self.prepare_role_avatars(source,city_capacity).await
    }
    pub fn install_fire_people(&mut self,member:usize,ready:ReadyCityAvatars,source:&AvatarSource)->Result<()> {
        ready.check(self)?;ensure!(ready.owns(source),"fire person model owner");
        ensure!(member<2,"actual Source medic member");self.fire_people[member]=Some(ready);Ok(())
    }
    pub fn fire_people_ready(&self,member:usize,source:&AvatarSource,city_capacity:usize)->bool {
        self.fire_people.get(member).and_then(Option::as_ref).is_some_and(|p|p.check(self).is_ok()&&p.owns(source)&&p.frame.status.capacity==city_capacity)
    }
    pub fn update_fire_people(&mut self,member:usize,source:&AvatarSource,input:&[Instance<'_>])->Result<()> {
        let p=self.fire_people.get(member).and_then(Option::as_ref).context("actual fire role not installed")?;
        p.check(self)?;ensure!(p.owns(source),"fire person update model owner");
        let p=self.fire_people[member].as_mut().unwrap();p.frame.prepare(source,input)?;
        if !p.frame.packed.is_empty(){let bytes=bytemuck::cast_slice(&p.frame.packed);let writes=p.pose.write(&self.queue,bytes);
            if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}
        Ok(())
    }
    pub fn update_fire_packets(&mut self,member:usize,source:&AvatarSource,input:&[(CityActorId,AvatarDrawPacket)])->Result<()>{
        let p=self.fire_people.get(member).and_then(Option::as_ref).context("actual fire role not installed")?;p.check(self)?;ensure!(p.owns(source),"fire person packet model owner");
        let p=self.fire_people[member].as_mut().unwrap();p.frame.prepare_iter(source,input.iter().map(|(id,packet)|Instance{id:*id,packet}))?;
        if !p.frame.packed.is_empty(){let bytes=bytemuck::cast_slice(&p.frame.packed);let writes=p.pose.write(&self.queue,bytes);if self.profiling{let mut n=self.uploads.lock().unwrap();n.0+=bytes.len()as u64;n.1+=writes;}}Ok(())
    }
    pub fn clear_fire_people(&mut self){for p in self.fire_people.iter_mut().flatten(){p.frame.clear();}}
    pub(crate) fn check_fire_people_source(&self)->Result<()>{for p in self.fire_people.iter().flatten(){p.check(self)?;ensure!(p.source.is_some(),"fire role Source profile");}Ok(())}
    pub fn fire_people_status(&self)->Option<MedicalPeopleStatus<'_>>{
        if self.fire_people.iter().all(Option::is_none){return None;}
        Some(MedicalPeopleStatus{
            capacity:self.fire_people.iter().flatten().map(|p|p.frame.status.capacity).max().unwrap_or(0),
            visible:self.fire_people.iter().flatten().map(|p|p.frame.ids.len()).sum(),
            ids:std::array::from_fn(|i|self.fire_people[i].as_ref().map(|p|p.frame.ids.as_slice())),
            buffers:self.fire_people.iter().flatten().map(ReadyCityAvatars::buffer_bytes).sum(),
            textures:self.fire_people.iter().flatten().map(ReadyCityAvatars::texture_bytes).sum(),
            cpu:self.fire_people.iter().flatten().map(ReadyCityAvatars::retained_cpu_bytes).sum(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    use sop_world::models::avatar::{AvatarAppearance, AvatarChoice};
    #[test]
    fn shared_program_still_requires_each_complete_pose_room() {
        use crate::road_pose::Mode::{Storage, UintTexture};
        for n in [1, 8, sop_core::refuse::FIGURES, 48, 1024, MAX_ROLE_INSTANCES] {
            let buffer = (n * PACKED_POSE_BYTES) as u64;
            let texture = crate::road_pose::avatar::bytes(n) as u64;
            check_pose_room(Storage, n, buffer, 0).unwrap();
            check_pose_room(UintTexture, n, 0, texture).unwrap();
            assert!(check_pose_room(Storage, n, buffer - 1, 0).is_err());
            assert!(check_pose_room(UintTexture, n, 0, texture - 1).is_err());
            assert!(check_pose_room(Storage, n, 0, texture).is_err());
            assert!(check_pose_room(UintTexture, n, buffer, 0).is_err());
        }
    }

    fn prepared() -> PreparedAvatar {
        let root =
            std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("rocketbox");
        let read = |n| std::fs::read(root.join(n)).unwrap();
        PreparedAvatar::prepare(
            AvatarChoice::new(9).unwrap(),
            &read("male-adult-07.glb"),
            &read("clips.bin"),
            &read("actions.bin"),
            AvatarAppearance {
                look: None,
                outfit: -1,
            },
        )
        .unwrap()
    }
    #[test]
    #[ignore="Sequential actual catalogue CPU/texture invoice for the required remaining donor preparation; no device claim"]
    fn actual_fourteen_donor_retained_and_upload_invoices_before_shared_bank_design(){
        let root=std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("rocketbox");
        let motion=std::fs::read(root.join("clips.bin")).unwrap();let actions=std::fs::read(root.join("actions.bin")).unwrap();
        let mut total_cpu=0usize;let mut total_textures=0u64;let mut total_geometry=0u64;
        let mut shared_scratch=None;
        for i in 0..14{let choice=AvatarChoice::new(i).unwrap();let encoded=std::fs::read(root.join(format!("{}.glb",choice.id()))).unwrap();
            let mut p=PreparedAvatar::prepare(choice,&encoded,&motion,&actions,AvatarAppearance{look:None,outfit:-1}).unwrap();let one=gpu_bytes(&p,&wgpu::Limits::default(),1).unwrap();let pose=48*PACKED_POSE_BYTES;let controller=p.controller_quote().unwrap();
            total_cpu+=p.retained_bytes();total_textures+=one.textures;total_geometry+=one.buffers-PACKED_POSE_BYTES as u64;
            println!("{}",serde_json::json!({"donor":choice.id(),"choice":i,"encoded":encoded.len(),"rig_nodes":p.source.rig.nodes.len(),"prepared_cpu":p.retained_bytes(),"one_pose_gpu_buffers":one.buffers,"rgba_gpu_textures_with_neutral":one.textures,"immutable_gpu_buffers":one.buffers-PACKED_POSE_BYTES as u64,"naive48_cpu_coordinator":role_cpu_capacity_bytes(&p,48).unwrap(),"naive48_pose_current":pose,"naive48_pose_queue":pose,"cold_one_pose_complete_upload":one.total(),"temporary_single_pose":5376,"controller":controller}));
            // The one mounted evaluator changes fitted donor identity without
            // allocating another node bank or changing an already made packet.
            let action=sop_world::models::avatar::AvatarAction{name:"bike",time:0.37,from:None,from_time:0.,from_weight:0.,looped:true,from_looped:true,blend:false,gait:1.,phase:0.,foot_down:0.};
            let mut weights=sop_world::models::avatar::MountedWeights::default();weights.consume(0.25,0.).unwrap();
            let mut direct=p.clips.evaluator(&p.source).unwrap();
            let expected=p.mounted_packet(&mut direct,weights,action,glam::DMat4::IDENTITY,1.,-1).unwrap();
            let scratch=shared_scratch.get_or_insert_with(||p.clips.evaluator(&p.source).unwrap());
            let paid=scratch.retained_bytes();scratch.rebind_source_scratch(&p.source,&p.clips).unwrap();
            let actual=p.mounted_packet(scratch,weights,action,glam::DMat4::IDENTITY,1.,-1).unwrap();
            assert_eq!(scratch.retained_bytes(),paid,"same prepaid evaluator storage for all actual rigs");
            assert_eq!(bytemuck::bytes_of(actual.uniform()),bytemuck::bytes_of(expected.uniform()),"actual fitted donor clip/first claim parity");
            p.release_upload_pixels();let retained=p.retained_bytes();let rebuilt=p.rebuild_upload().unwrap();
            assert!(rebuilt.source.owns(&p.source.identity())&&actual.owns(&rebuilt.source));
            assert!(rebuilt.clips.owns(&p.source));assert!(rebuilt.retained_bytes()>retained);
            let again=p.mounted_packet(scratch,weights,action,glam::DMat4::IDENTITY,1.,-1).unwrap();
            assert_eq!(bytemuck::bytes_of(actual.uniform()),bytemuck::bytes_of(again.uniform()),"upload release/recovery never advances the accepted pose");
        }
        assert_eq!(total_textures,282_765_952,"actual full RGBA chains +14 neutral normals; M013 is not a representative donor");
        println!("{}",serde_json::json!({"actual14_prepared_cpu_sum":total_cpu,"actual14_texture_sum":total_textures,"actual14_immutable_buffer_sum":total_geometry,"scope":"sequential real preparation invoices; no fourteen simultaneous banks or joint fit asserted"}));
    }
    #[test]
    fn actual_m013_bank_shares_assets_and_has_bounded_explicit_capacity() {
        let p = prepared();
        let one = gpu_bytes(&p, &wgpu::Limits::default(), 1).unwrap();
        let eight = gpu_bytes(&p, &wgpu::Limits::default(), 8).unwrap();
        assert_eq!(one.textures, 38_098_248);
        assert_eq!(eight.textures, one.textures);
        assert_eq!(eight.buffers - one.buffers, 7 * PACKED_POSE_BYTES as u64);
        assert!(eight.total() < super::super::MAX_AVATAR_GPU_BYTES as u64);
        let source48 = source_people_gpu_bytes(&p, &wgpu::Limits::default(), 48).unwrap();
        assert_eq!(source48.textures, one.textures);
        let portable=source_people_portable_gpu_bytes(&p,&wgpu::Limits::default(),48).unwrap();
        assert_eq!(portable.textures-source48.textures,262_144);
        assert_eq!(source48.buffers-portable.buffers,48*PACKED_POSE_BYTES as u64);
        assert_eq!(source48.buffers - one.buffers, 47 * PACKED_POSE_BYTES as u64);
        assert!(source48.total() < super::super::MAX_AVATAR_GPU_BYTES as u64);
        let frame48 = Frame::role(48).unwrap();
        assert!(frame48.cpu_bytes() <= source_people_cpu_capacity_bytes(&p, 48).unwrap());
        assert!(source_people_cpu_capacity_bytes(&p, 49).is_err());
        assert!(source_people_gpu_bytes(&p, &wgpu::Limits::default(), 0).is_err());
        // Same portable ABI/entry loop, now also the actual Source police
        // pair. No GPU is created and ordinary M013 capacity remains48.
        let root=std::env::var_os("SOP_TEST_ASSETS").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public")).join("rocketbox");
        let read=|name|std::fs::read(root.join(name)).unwrap();
        let mut police=[
            PreparedAvatar::prepare_police_member(0,&read("male-adult-10.glb"),&read("police-male-adult-10.ktx2"),&read("clips.bin"),&read("actions.bin")).unwrap(),
            PreparedAvatar::prepare_police_member(1,&read("female-adult-05.glb"),&read("police-female-adult-05.ktx2"),&read("clips.bin"),&read("actions.bin")).unwrap(),
        ];
        assert_eq!(crate::road_pose::avatar::bytes(8),45_056);
        for role in &police{
            let storage=gpu_bytes(role,&wgpu::Limits::default(),8).unwrap();
            let portable=police_people_portable_gpu_bytes(role,&wgpu::Limits::default()).unwrap();
            assert_eq!(portable.textures-storage.textures,45_056);
            assert_eq!(storage.buffers-portable.buffers,8*PACKED_POSE_BYTES as u64);
        }
        let pair=police_people_portable_pair_gpu_bytes([&police[0],&police[1]],&wgpu::Limits::default()).unwrap();
        let storage=police_people_pair_gpu_bytes([&police[0],&police[1]],&wgpu::Limits::default()).unwrap();
        assert_eq!(pair.total()-storage.total(),3_840);
        assert!(police_people_portable_pair_gpu_bytes([&police[1],&police[0]],&wgpu::Limits::default()).is_err());
        assert!(police_people_portable_gpu_bytes(&p,&wgpu::Limits::default()).is_err());
        let image=police[0].source.images.iter().position(|im|im.name=="police-male-adult-10").unwrap();
        police[0].source.images[image].encoded[0]^=1;
        assert!(police_people_portable_gpu_bytes(&police[0],&wgpu::Limits::default()).is_err());
        police[0].source.images[image].encoded[0]^=1;
        police[0].source.choice=AvatarChoice::new(9).unwrap();
        assert!(police_people_portable_gpu_bytes(&police[0],&wgpu::Limits::default()).is_err());
        println!("M013 Source48 retained buffers={} textures={} cpu={} temporary pose={}", source48.buffers, source48.textures, source_people_cpu_capacity_bytes(&p, 48).unwrap(), 48 * PACKED_POSE_BYTES);
        for cap in [0, 9, usize::MAX] {
            assert!(validate_limits(&wgpu::Limits::default(), cap).is_err());
            assert!(Frame::new(cap).is_err());
        }
        let limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        };
        assert!(validate_limits(&limits, 1).is_err());
        println!(
            "M013 city bank cap1 buffers={} textures={} total={}, cap8 buffers={} CPU posecapacity={}",
            one.buffers,
            one.textures,
            one.total(),
            eight.buffers,
            8 * PACKED_POSE_BYTES
        );
    }
    #[test]
    fn real_id_reordering_phone_flags_and_wrong_packet_rejection_are_atomic_without_allocations() {
        let p = prepared();
        let controller = p.controller(1, 1).unwrap();
        let packet = p.pose(&controller).unwrap();
        let phone = AvatarDrawPacket::new(
            &p.source,
            controller.evaluator(),
            glam::DMat4::IDENTITY,
            p.dye,
            &p.phone,
            true,
        )
        .unwrap();
        let foreign = prepared();
        let fc = foreign.controller(1, 1).unwrap();
        let foreign_packet = foreign.pose(&fc).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, MAX_INSTANCES).unwrap();
        let leases: Vec<_> = (0..MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let mut instances: [Instance<'_>; MAX_INSTANCES] = std::array::from_fn(|i| Instance {
            id: leases[i].id(),
            packet: if i == 0 { &phone } else { &packet },
        });
        let mut frame = Frame::new(MAX_INSTANCES).unwrap();
        let cap = frame.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..64 {
            instances.rotate_left(1);
            frame.prepare(&p.source, &instances).unwrap();
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(frame.cpu_bytes(), cap);
        assert_eq!(frame.status.visible, 8);
        assert_eq!(frame.status.phones, 1);
        for (i, v) in instances.iter().enumerate() {
            assert_eq!(frame.status.ids[i], v.id.encoded());
            assert_eq!(
                frame.packed[i].control[0],
                u32::from(v.packet.phone_visible())
            );
            assert_eq!(
                &bytemuck::bytes_of(&frame.packed[i].pose)[..v.packet.upload_bytes()],
                v.packet.bytes()
            );
        }
        let before = bytemuck::cast_slice::<Packed, u8>(&frame.packed).to_vec();
        let mut bad = instances;
        bad[0].packet = &foreign_packet;
        assert!(frame.prepare(&p.source, &bad).is_err());
        let mut bad = instances;
        bad[0].id = bad[1].id;
        assert!(frame.prepare(&p.source, &bad).is_err());
        let oversized: Vec<_> = instances
            .iter()
            .copied()
            .chain(instances[..1].iter().copied())
            .collect();
        assert!(frame.prepare(&p.source, &oversized).is_err());
        assert_eq!(bytemuck::cast_slice::<Packed, u8>(&frame.packed), before);
        #[cfg(not(target_arch="wasm32"))]
        {
            let simple:[crate::simple_people::Instance;6]=std::array::from_fn(|i|crate::simple_people::Instance{id:instances[i+2].id,frame:glam::Mat4::IDENTITY.to_cols_array_2d(),sample:sop_world::models::BakedSample{rows:[0;4],mix:[0.,0.,0.,1.]},look:sop_world::models::avatar::AvatarLook::from_hex([0x1f3a68,0x1a2438,0xe3b99a,0x15233f],true).unwrap(),figure_size:1.});
            crate::city_cars::tests::ALLOCS.set(Some(0));
            for _ in 0..64{frame.mixed(&p.source,instances[..2].iter().copied(),simple.into_iter(),1).unwrap();}
            assert_eq!(crate::city_cars::tests::ALLOCS.replace(None),Some(0));assert_eq!(frame.cpu_bytes(),cap);
            let(offset,used)=mixed_extent(8,2,6).unwrap();assert_eq!(frame.simple,(offset,6));assert_eq!(frame.payload().len(),used);assert_eq!(frame.status.visible,2);assert_eq!(frame.ids.len(),8);
            for(i,input)in simple.iter().enumerate(){let packed=crate::simple_people::pack_validated(input);assert_eq!(&frame.payload()[offset+i*160..offset+(i+1)*160],bytemuck::bytes_of(&packed));}
            let accepted=frame.payload().to_vec();let mut duplicate=simple;duplicate[0].id=instances[0].id;
            assert!(frame.mixed(&p.source,instances[..2].iter().copied(),duplicate.into_iter(),1).is_err());assert_eq!(frame.payload(),accepted);
            for capacity in [1,2,8,16,48,1024]{for full in 0..=capacity{let simple=capacity-full;let(offset,used)=mixed_extent(capacity,full,simple).unwrap();assert!(used<=capacity*PACKED_POSE_BYTES);if simple>0{assert!(offset.is_multiple_of(160));assert!(offset-full*PACKED_POSE_BYTES<160);assert_eq!(used,offset+160*simple);}}}
        }
        frame.clear();
        assert_eq!(frame.status.visible, 0);
        assert_eq!(frame.cpu_bytes(), cap);
        // A recycled slot's actual CityId generation never aliases the prior ID.
        let single = CityIds::new(&budget, 1).unwrap();
        let lease = single.allocate().unwrap();
        let old = lease.id();
        drop(lease);
        let lease = single.allocate().unwrap();
        assert_ne!(old, lease.id());
    }
    #[test]
    fn all_three_shader_variants_preserve_full_skin_and_instance_owned_fragment_inputs() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = crate::road_pose::avatar::shader(shader(profile).unwrap(),crate::road_pose::Mode::Storage).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
            let info = wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            let (_, ty) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("CityPose"))
                .unwrap();
            let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
                panic!()
            };
            assert_eq!(*span, PACKED_POSE_BYTES as u32);
            assert_eq!(members[1].offset, 5376);
            assert!(code.contains("@builtin(instance_index)"));
            assert!(code.contains("@interpolate(flat) person:u32"));
            assert!(code.contains("poses[in.person].pose.body.top"));
            assert!(code.contains("poses[in.person].pose.body.bottom"));
            assert!(code.contains("poses[instance].pose.body.bones[in.joints[i]]"));
            for (i,entry) in module.entry_points.iter().enumerate() {
                let active=info.get_entry_point(i);
                for (id,expr) in entry.function.expressions.iter() {
                    if matches!(expr,wgpu::naga::Expression::Load{..}) {
                        let ty=active[id].ty.inner_with(&module.types);
                        assert!(!matches!(ty,wgpu::naga::TypeInner::Struct{span,..} if *span>=5120),
                            "{} copied the complete skeleton",entry.name);
                        assert!(!matches!(ty,wgpu::naga::TypeInner::Array{stride:64,..}),
                            "{} copied an entire matrix array",entry.name);
                    }
                }
            }
            assert!(code.contains("poses[instance].control.x==0u"));
            assert!(!code.contains("var<uniform> pose:Pose"));
        }
    }
    #[test]
    fn scene_identity_generation_profile_samples_and_async_send_contract_are_explicit() {
        let token = Arc::new(());
        let owner = SceneOwner {
            token: token.clone(),
            generation: 7,
            profile: SourceProfile::BaseLightingAtmosphereNoPost,
            samples: 4,
        };
        owner.check_parts(&token, 7, owner.profile, 4).unwrap();
        assert!(
            owner
                .check_parts(&Arc::new(()), 7, owner.profile, 4)
                .is_err()
        );
        assert!(owner.check_parts(&token, 8, owner.profile, 4).is_err());
        assert!(
            owner
                .check_parts(&token, 7, SourceProfile::BaseLightingNoPost, 4)
                .is_err()
        );
        assert!(owner.check_parts(&token, 7, owner.profile, 1).is_err());
        fn compile_send(renderer: &Renderer, source: &PreparedAvatar) {
            fn send(_: impl Send) {}
            send(renderer.prepare_city_avatars(source, 1));
        }
        let _ = compile_send;
    }
}

#[cfg(not(target_arch="wasm32"))]
impl Renderer {
    pub(crate) fn flush_source_civilian_pose(&self)->Result<bool>{
        use std::sync::atomic::Ordering;
        let Some(bank)=&self.city_avatars else{return Ok(false);};
        if !bank.pose_dirty.load(Ordering::Acquire){return Ok(false);}
        bank.check(self)?;bank.pose_dirty.store(false,Ordering::Release);
        if bank.frame.packed.is_empty(){return Ok(false);}
        let bytes=bytemuck::cast_slice(&bank.frame.packed);let writes=bank.pose.write(&self.queue,bytes);
        if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=bytes.len()as u64;u.1+=writes;}
        Ok(true)
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyCityAvatars {
    /// Immutable pooling authenticates the existing bank before taking its real
    /// loan. Its private picture/geometry fields remain owned by this module.
    pub(super) fn check_immutable_adoption(&self,renderer:&Renderer,source:&PreparedAvatar)->Result<()>{
        self.check(renderer)?;
        ensure!(self.owns(&source.source)&&self.frame.status.capacity==48&&self.donors.is_empty()
            &&self._textures.len()==source.source.images.len()+1,"actual accepted M013 adoption owner/room/images");
        Ok(())
    }
    pub(super) fn adopt_immutable_credit(&mut self,credit:Arc<super::immutable::Resident>,mut image:impl FnMut(usize,&super::Image))->(Streams,Streams){
        self.pose_credit=Some(Arc::clone(&credit));self.body.credit=Some(Arc::clone(&credit));self.phone.credit=Some(Arc::clone(&credit));
        for (i,picture)in self._textures.iter_mut().enumerate(){picture._credit=Some(Arc::clone(&credit));image(i,picture);}
        self.texture_bytes=0;(self.body.clone(),self.phone.clone())
    }
}

#[test]
fn role_picture_includes_simple_ids_without_extending_pose_draw() {
    let mut f = Frame::role(16).unwrap();
    f.status.visible = 1;
    f.ids.extend(3..14);
    let status = f.picture_status();
    assert_eq!(status.visible, 11);
    assert_eq!(status.ids, [3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(f.status.visible, 1);
    f.clear();
    assert_eq!(f.picture_status().visible, 0);
}
