//! Inactive complete Rocketbox GPU resources; explicit view dispatch retains the
//! simple overhead kit. No file IO, animation transitions or first-use resources.
use crate::pipeline_builds::PipelineBuild as _;
use crate::{Renderer, actors::Actor, diagnostics::DrawStats};
use anyhow::{Context as _, Result, ensure};
use sop_world::models::{
    ActorVertex, ModelIdentity,
    avatar::{
        AvatarAlpha, AvatarDrawPacket, AvatarDyeRegions, AvatarSource, AvatarSurfaceVertex,
        AvatarUniform, PreparedAvatar,
        texture::{Texture, TextureSpace},
    },
};
use std::{ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
pub mod city;
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod immutable;
#[cfg(not(target_arch="wasm32"))]
pub use immutable::CacheHandoff as AvatarCacheHandoff;
#[cfg(not(target_arch="wasm32"))]
use immutable::Image;
#[cfg(target_arch="wasm32")]
type Image=wgpu::Texture;
fn own_image(texture:wgpu::Texture)->Image{#[cfg(not(target_arch="wasm32"))]{Image{texture,_credit:None}}#[cfg(target_arch="wasm32")]{texture}}
pub const MAX_AVATAR_GPU_BYTES: usize = 64 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaterialUniform {
    pub dye: AvatarDyeRegions,
    pub base: [f32; 4],
    /// normalScale.xy, alpha cutoff (-1 opaque), roughness.
    pub surface: [f32; 4],
    /// normal map, body dye, vertex colors, metallic.
    pub flags: [f32; 4],
}
impl MaterialUniform {
    pub fn body(source: &PreparedAvatar, draw: usize) -> Self {
        let d = &source.source.draws[draw];
        let m = &source.source.materials[d.material];
        Self {
            dye: source.wardrobe.regions(),
            base: m.base_color,
            surface: [
                m.normal_scale[0],
                m.normal_scale[1],
                match m.alpha {
                    AvatarAlpha::Opaque => -1.,
                    AvatarAlpha::Mask(c) => c,
                },
                m.roughness,
            ],
            flags: [
                f32::from(m.normal_image.is_some()),
                f32::from(m.name.ends_with("_body")),
                f32::from(d.vertex_colors),
                m.metallic,
            ],
        }
    }
    fn phone(source: &PreparedAvatar) -> Self {
        Self {
            dye: bytemuck::Zeroable::zeroed(),
            base: [
                source.phone.color[0],
                source.phone.color[1],
                source.phone.color[2],
                1.,
            ],
            surface: [1., 1., -1., 1.],
            flags: [0.; 4],
        }
    }
}
pub fn sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source avatar repeat linear authored mips"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 1,
        ..Default::default()
    }
}
pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const SURFACE: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![5=>Float32x2,6=>Float32];
    [
        Actor::layout(),
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<AvatarSurfaceVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &SURFACE,
        },
    ]
}
#[derive(Clone, Copy, Debug)]
pub struct AvatarGpuBytes {
    pub buffers: u64,
    pub textures: u64,
}
impl AvatarGpuBytes {
    pub fn total(self) -> u64 {
        self.buffers + self.textures
    }
}
/// CPU preflight. Both actual device limits and Portable's negotiated limits are
/// checked by the same path; this does not imply actual browser acceptance.
pub fn validate_source(source: &PreparedAvatar, limits: &wgpu::Limits) -> Result<AvatarGpuBytes> {
    let s = &source.source;
    ensure!(
        source.clips.owns(s)
            && source.phone.owns(s)
            && source.wardrobe.id == s.choice.id()
            && s.vertices.len() == s.surface.len()
            && !s.vertices.is_empty()
            && !s.indices.is_empty()
            && !s.draws.is_empty()
            && s.draws.len() <= 8
            && !s.materials.is_empty()
            && s.materials.len() <= 8,
        "incomplete avatar GPU source/owner"
    );
    ensure!(
        limits.max_vertex_buffers >= 2
            && limits.max_vertex_attributes >= 7
            && limits.max_vertex_buffer_array_stride >= 68
            && limits.max_uniform_buffer_binding_size >= 5376
            && limits.max_bind_groups >= 3
            && limits.max_bindings_per_bind_group >= 4
            && limits.max_uniform_buffers_per_shader_stage >= 3
            && limits.max_sampled_textures_per_shader_stage >= 2
            && limits.max_samplers_per_shader_stage >= 1
            && limits.max_inter_stage_shader_variables >= 5,
        "avatar vertex/uniform/material limits unsupported"
    );
    ensure!(
        s.indices.iter().all(|&i| (i as usize) < s.vertices.len())
            && s.vertices.iter().all(|v| v.joints.iter().all(|&i| i < 80)
                && v.weights.iter().all(|w| (0. ..=1.).contains(w))
                && v.weights.iter().sum::<f32>() > 0.
                && v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.color)
                    .chain(&v.weights)
                    .all(|v| v.is_finite()))
            && s.surface.iter().all(|v| v.uv.iter().all(|v| v.is_finite())
                && v.alpha.is_finite()
                && (0. ..=1.).contains(&v.alpha))
            && source
                .phone
                .indices
                .iter()
                .all(|&i| (i as usize) < source.phone.vertices.len())
            && source.phone.vertices.iter().all(|v| v
                .position
                .iter()
                .chain(&v.normal)
                .all(|v| v.is_finite()))
            && source
                .phone
                .color
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(v)),
        "invalid avatar streams"
    );
    let mut end = 0;
    for d in &s.draws {
        ensure!(
            d.material < s.materials.len()
                && d.indices.start == end
                && d.indices.end <= s.indices.len() as u32
                && d.indices.end > d.indices.start
                && (d.indices.end - d.indices.start).is_multiple_of(3),
            "invalid avatar draw ranges"
        );
        end = d.indices.end;
    }
    ensure!(
        end == s.indices.len() as u32,
        "incomplete avatar draw ranges"
    );
    ensure!(
        source.textures.len() == s.images.len() && !source.textures.is_empty(),
        "avatar authored upload chains missing"
    );
    let mut textures = 4u64;
    for (t, image) in source.textures.iter().zip(&s.images) {
        let info = image.info;
        ensure!(
            t.space == info.space
                && t.levels.len() == info.levels as usize
                && info.width <= limits.max_texture_dimension_2d
                && info.height <= limits.max_texture_dimension_2d,
            "avatar mip/texture limits mismatch"
        );
        for (i, mip) in t.levels.iter().enumerate() {
            let (w, h) = ((info.width >> i).max(1), (info.height >> i).max(1));
            ensure!(
                mip.width == w && mip.height == h && mip.rgba.len() == w as usize * h as usize * 4,
                "invalid authored avatar mip payload"
            );
            textures += mip.rgba.len() as u64;
        }
    }
    for m in &s.materials {
        ensure!(
            m.double_sided
                && m.color_image < source.textures.len()
                && source.textures[m.color_image].space == TextureSpace::Srgb
                && m.normal_image.is_none_or(|i| i < source.textures.len()
                    && source.textures[i].space == TextureSpace::LinearNormal)
                && m.base_color
                    .iter()
                    .chain(&m.normal_scale)
                    .all(|v| v.is_finite())
                && m.roughness.is_finite()
                && (0. ..=1.).contains(&m.roughness)
                && m.metallic.is_finite()
                && (0. ..=1.).contains(&m.metallic),
            "unsupported source avatar material"
        );
        if let AvatarAlpha::Mask(c) = m.alpha {
            ensure!(
                c.is_finite() && (0. ..=1.).contains(&c),
                "invalid avatar alpha cutoff"
            );
        }
    }
    let sizes = [
        s.vertices.len() * 68,
        s.surface.len() * 12,
        s.indices.len() * 4,
        source.phone.vertices.len() * 68,
        source.phone.surface.len() * 12,
        source.phone.indices.len() * 4,
        std::mem::size_of::<AvatarUniform>(),
        std::mem::size_of::<MaterialUniform>(),
    ];
    ensure!(
        sizes
            .iter()
            .all(|&n| n > 0 && n as u64 <= limits.max_buffer_size)
            && source.phone.vertices.len() == 24
            && source.phone.surface.len() == 24
            && source.phone.indices.len() == 36,
        "avatar buffer limits/required phone mismatch"
    );
    let buffers = sizes[..7].iter().sum::<usize>() + sizes[7] * (s.draws.len() + 1);
    let result = AvatarGpuBytes {
        buffers: buffers as u64,
        textures,
    };
    ensure!(
        result.total() <= MAX_AVATAR_GPU_BYTES as u64,
        "avatar GPU payload budget"
    );
    Ok(result)
}
#[derive(Clone)]
struct Streams {
    vertices: wgpu::Buffer,
    surface: wgpu::Buffer,
    indices: wgpu::Buffer,
    #[cfg(not(target_arch="wasm32"))]
    credit:Option<Arc<immutable::Resident>>,
}
impl Streams {
    fn new(
        device: &wgpu::Device,
        vertices: &[ActorVertex],
        surface: &[AvatarSurfaceVertex],
        indices: &[u32],
    ) -> Self {
        let upload = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            #[cfg(not(target_arch="wasm32"))]
            credit:None,
            vertices: upload(
                "retained avatar vertices",
                bytemuck::cast_slice(vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            surface: upload(
                "retained avatar UV alpha",
                bytemuck::cast_slice(surface),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: upload(
                "retained avatar indices",
                bytemuck::cast_slice(indices),
                wgpu::BufferUsages::INDEX,
            ),
        }
    }
    fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, range: Range<u32>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.surface.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(range, 0, 0..1);
    }
    fn bytes(&self) -> u64 {
        #[cfg(not(target_arch="wasm32"))]
        if self.credit.is_some(){return 0;}
        self.raw_bytes()
    }
    fn raw_bytes(&self)->u64{
        self.vertices.size() + self.surface.size() + self.indices.size()
    }
}
struct MaterialDraw {
    head: bool,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    indices: Range<u32>,
}
#[cfg(not(target_arch="wasm32"))]
#[path="avatar/replacement.rs"]
mod replacement;
pub struct ReadyAvatar {
    owner: ModelIdentity,
    renderer: Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    replacement: Option<replacement::Scope>,
    body: Streams,
    phone: Streams,
    pose: wgpu::Buffer,
    pose_bind: wgpu::BindGroup,
    pub(super) pose_layout: wgpu::BindGroupLayout,
    pub(super) material_layout: wgpu::BindGroupLayout,
    materials: Vec<MaterialDraw>,
    pipelines: [wgpu::RenderPipeline; 2],
    _textures: Vec<Image>,
    _sampler: wgpu::Sampler,
    texture_bytes: u64,
    phone_visible: bool,
    #[cfg(not(target_arch="wasm32"))]
    staged_pose:std::sync::Mutex<Option<sop_world::models::avatar::AvatarUniform>>,
    /// CPU RGBA upload payload (authored chains plus four-byte neutral normal).
    /// Original pixel ownership stays in PreparedAvatar until the host releases it.
    pub preparation_chain_bytes: u64,
}
/// The player's figure for a picture drawn elsewhere, sharing its geometry and clothes.
#[cfg(not(target_arch="wasm32"))]
pub struct FigureParts {
    pub pose_layout: wgpu::BindGroupLayout,
    pub material_layout: wgpu::BindGroupLayout,
    pub vertices: [wgpu::Buffer; 2],
    pub indices: wgpu::Buffer,
    pub draws: Vec<(wgpu::BindGroup, Range<u32>)>,
}
#[cfg(not(target_arch="wasm32"))]
impl Renderer {
    pub fn figure_parts(&self) -> Option<FigureParts> {
        self.detailed_avatar.as_ref().map(|a| FigureParts {
            pose_layout: a.pose_layout.clone(),
            material_layout: a.material_layout.clone(),
            vertices: [a.body.vertices.clone(), a.body.surface.clone()],
            indices: a.body.indices.clone(),
            draws: a.materials[..a.materials.len() - 1].iter().map(|m| (m.bind.clone(), m.indices.clone())).collect(),
        })
    }
    /// The same for one of the street's fourteen people, once they are loaded.
    pub fn donor_parts(&self, source: &AvatarSource) -> Option<FigureParts> {
        let own = self.detailed_avatar.as_ref()?;
        let (body, materials) = self.city_avatars.as_ref()?.donor_streams(source)?;
        Some(FigureParts {
            pose_layout: own.pose_layout.clone(),
            material_layout: own.material_layout.clone(),
            vertices: [body.vertices.clone(), body.surface.clone()],
            indices: body.indices.clone(),
            draws: materials[..materials.len() - 1].iter().map(|m| (m.bind.clone(), m.indices.clone())).collect(),
        })
    }
    pub fn figure_indices(&self) -> Option<&wgpu::Buffer> {
        self.detailed_avatar.as_ref().map(|a| &a.body.indices)
    }
}
struct AvatarAssets {
    body: Streams,
    phone: Streams,
    material_layout: wgpu::BindGroupLayout,
    materials: Vec<MaterialDraw>,
    textures: Vec<Image>,
    sampler: wgpu::Sampler,
    texture_bytes: u64,
}

impl ReadyAvatar {
    #[cfg(windows)]
    pub(crate) fn nr_body<'a>(
        &'a self,
        pose: &'a sop_world::models::avatar::AvatarBodyUniform,
    ) -> crate::dlss_nr::SkinBody<'a> {
        crate::dlss_nr::SkinBody {
            id: 0,
            pose,
            vertices: &self.body.vertices,
            indices: &self.body.indices,
        }
    }
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.pose.size()}
    pub fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.owner)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.body.bytes()
            + self.phone.bytes()
            + self.pose.size()
            + self.materials.iter().map(|m| m.uniform.size()).sum::<u64>()
    }
    pub fn texture_bytes(&self) -> u64 {
        self.texture_bytes
    }
    pub fn retained_bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes()
    }
    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats,first_person:bool) {
        self.draw_with_refs(pass,stats,[&self.pipelines[0],&self.pipelines[1]], first_person);
    }
    pub(super) fn draw_with<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        pipelines: &'a [wgpu::RenderPipeline; 2],
    ) {
        // Lamp and sun shadows retain every part of the figure.
        self.draw_with_refs(pass,stats,[&pipelines[0],&pipelines[1]],false);
    }
    pub(super) fn draw_with_refs<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats,pipelines:[&'a wgpu::RenderPipeline;2], hide_head:bool){
        pass.set_bind_group(1, &self.pose_bind, &[]);
        pass.set_pipeline(pipelines[0]);
        for m in &self.materials[..self.materials.len() - 1] {
            if hide_head && m.head { continue; }
            pass.set_bind_group(2, &m.bind, &[]);
            self.body.draw(pass, m.indices.clone());
            stats.actor_draws += 1;
            stats.triangles += u64::from(m.indices.end - m.indices.start) / 3;
        }
        if self.phone_visible {
            let m = self.materials.last().unwrap();
            pass.set_pipeline(pipelines[1]);
            pass.set_bind_group(2, &m.bind, &[]);
            self.phone.draw(pass, m.indices.clone());
            stats.actor_draws += 1;
            stats.triangles += 12;
        }
    }
}
fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, texture: &Texture) -> wgpu::Texture {
    let first = &texture.levels[0];
    let gpu = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained authored avatar KTX chain"),
        size: wgpu::Extent3d {
            width: first.width,
            height: first.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: texture.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: match texture.space {
            TextureSpace::Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            TextureSpace::LinearNormal => wgpu::TextureFormat::Rgba8Unorm,
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (i, mip) in texture.levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &gpu,
                mip_level: i as u32,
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
    gpu
}
impl Renderer {
    /// Real detailed-SELF candidate quote. Only complete, already-paid catalogue
    /// assets may reduce it; an absent/unprepared donor keeps the historical path.
    #[cfg(not(target_arch="wasm32"))]
    pub fn foreground_avatar_gpu_bytes(&self,source:&PreparedAvatar)->Result<AvatarGpuBytes>{
        let mut bytes=validate_source(source,&self.device.limits())?;
        if let Some(pool)=&self.avatar_immutable{
            pool.check(self)?;
            if pool.complete(source){
                let (buffers,textures)=pool.resource_bytes(source)?;
                bytes.buffers=bytes.buffers.checked_sub(buffers).context("actual foreground shared buffers")?;
                bytes.textures=bytes.textures.checked_sub(textures).context("actual foreground shared images")?;
            }
        }
        Ok(bytes)
    }

    fn avatar_materials(
        &self,
        source: &PreparedAvatar,
        textures: &[Image],
        material_layout: &wgpu::BindGroupLayout,
    ) -> (Vec<MaterialDraw>, wgpu::Sampler) {
        let s = &source.source;
        let fallback = s.images.len();
        let views: Vec<_> = textures
            .iter()
            .map(|t| t.create_view(&Default::default()))
            .collect();
        let sampler = self.device.create_sampler(&sampler());
        let mut materials = Vec::with_capacity(s.draws.len() + 1);
        for i in 0..=s.draws.len() {
            let (uniform, color, normal, indices) = if i < s.draws.len() {
                let draw = &s.draws[i];
                let m = &s.materials[draw.material];
                (
                    MaterialUniform::body(source, i),
                    m.color_image,
                    m.normal_image.unwrap_or(fallback),
                    draw.indices.clone(),
                )
            } else {
                (
                    MaterialUniform::phone(source),
                    0,
                    fallback,
                    0..source.phone.indices.len() as u32,
                )
            };
            let uniform = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("immutable source avatar material and regions"),
                    contents: bytemuck::bytes_of(&uniform),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("retained source avatar material"),
                layout: material_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[color]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[normal]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
            materials.push(MaterialDraw {
                head: s.draws.get(i).is_some_and(|d| {
                    let name = &s.materials[d.material].name;
                    ["_head", "_opacity", "_glasses"].iter().any(|suffix|name.ends_with(suffix))
                }),
                uniform,
                bind,
                indices,
            });
        }
        (materials, sampler)
    }
    fn check_avatar_inputs(&self, source: &PreparedAvatar) -> Result<AvatarGpuBytes> {
        let bytes = validate_source(source, &self.device.limits())?;
        for format in [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ] {
            let f = self.adapter.get_texture_format_features(format);
            ensure!(
                f.allowed_usages
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
                    && f.flags
                        .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
                "adapter cannot preserve avatar color/normal texture sampling"
            );
        }
        Ok(bytes)
    }

    // Shared by the single-player and instanced banks inside their own
    // validation and allocation scopes. No temporary player draw is needed
    // to upload a civilian's identical authored meshes and materials.
    fn avatar_assets(
        &self, source: &PreparedAvatar, compatible: Option<&ReadyAvatar>, bytes: AvatarGpuBytes,
    ) -> Result<AvatarAssets> {
        let material_layout = if let Some(current)=compatible{current.material_layout.clone()}else{
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("source avatar material layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(432),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                })};
        let s = &source.source;
        #[cfg(not(target_arch="wasm32"))]
        let aliases=if let Some(pool)=&self.avatar_immutable{pool.check(self)?;if pool.complete(source){Some(pool.assets(source)?)}else{None}}else{None};
        #[cfg(target_arch="wasm32")]
        let aliases:Option<(Streams,Streams,Vec<Image>)>=None;
        let shared=aliases.is_some();
        let body = if let Some((body,_,_))=&aliases{body.clone()}else{Streams::new(&self.device, &s.vertices, &s.surface, &s.indices)};
        let phone = if let Some((_,phone,_))=&aliases{phone.clone()}else{Streams::new(
            &self.device,
            &source.phone.vertices,
            &source.phone.surface,
            &source.phone.indices,
        )};
        let mut textures: Vec<_> = if shared{Vec::new()}else{source
            .textures
            .iter()
            .map(|t| own_image(upload_texture(&self.device, &self.queue, t)))
            .collect()};
        let flat = Texture {
            space: TextureSpace::LinearNormal,
            levels: vec![sop_world::models::avatar::texture::Mip {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 255],
            }],
        };
        if let Some((_,_,images))=aliases{textures=images;}else{textures.push(own_image(upload_texture(&self.device, &self.queue, &flat)));}
        let (materials, sampler) = self.avatar_materials(source, &textures, &material_layout);
        Ok(AvatarAssets {
            body, phone, material_layout, materials, textures, sampler,
            texture_bytes: if shared { 0 } else { bytes.textures },
        })
    }

    pub async fn prepare_avatar(&self, source: &PreparedAvatar) -> Result<ReadyAvatar> {
        self.prepare_avatar_with_layouts(source,None).await
    }
    async fn prepare_avatar_with_layouts(&self,source:&PreparedAvatar,compatible:Option<&ReadyAvatar>)->Result<ReadyAvatar>{
        let bytes = self.check_avatar_inputs(source)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pose_layout = if let Some(current)=compatible{current.pose_layout.clone()}else{self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("complete80 avatar pose layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(5376),
                    },
                    count: None,
                }],
            })};
        let s = &source.source;
        let AvatarAssets {
            body, phone, material_layout, materials, textures, sampler, texture_bytes,
        } = self.avatar_assets(source, compatible, bytes)?;
        let pose = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("retained avatar body and phone pose"),
                contents: &[0u8; 5376],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let pose_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained complete80 avatar pose"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pose.as_entire_binding(),
            }],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("retained Rocketbox body and phone"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&pose_layout),
                    Some(&material_layout),
                ],
                immediate_size: 0,
            });
        let shader = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("avatar.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../../../shaders/avatar.wgsl").into(),
                ),
            },self.shadow_quality());
        use crate::antialiasing::street_variants;
        let (pipelines, worker) = street_variants::prepare(self, |slot| {
            let phone = slot == 1;
            self.device
                .build_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(if phone {
                        "source FrontSide Lambert phone"
                    } else {
                        "source DoubleSide Rocketbox/MASK"
                    }),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(if phone { "vs_phone" } else { "vs_body" }),
                        compilation_options: Default::default(),
                        buffers: &vertex_layouts().map(Some),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(if phone { "fs_phone" } else { "fs_body" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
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
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
        }, street_variants::pop);
        // Pop both non-Send scope guards in LIFO order BEFORE awaiting either.
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        for result in worker { result.await?; }
        if let Some(error) = validation.or(oom) {
            anyhow::bail!("complete avatar GPU preparation: {error}");
        }
        let ready = ReadyAvatar {
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            #[cfg(not(target_arch="wasm32"))]
            replacement:None,
            body,
            phone,
            pose,
            pose_bind,
            pose_layout,
            material_layout,
            materials,
            pipelines,
            _textures: textures,
            _sampler: sampler,
            texture_bytes,
            phone_visible: false,
            #[cfg(not(target_arch="wasm32"))]
            staged_pose:std::sync::Mutex::new(None),
            preparation_chain_bytes: texture_bytes,
        };
        debug_assert!(ready.buffer_bytes()<=bytes.buffers);
        Ok(ready)
    }
    pub fn install_avatar(
        &mut self,
        mut ready: ReadyAvatar,
        source: &AvatarSource,
        initial: &AvatarDrawPacket,
    ) -> Result<()> {
        #[cfg(not(target_arch="wasm32"))]
        ensure!(ready.replacement.is_none(),"compatible SELF candidate requires live Source publication");
        let generation = self.next_source_generation()?;
        ensure!(
            Arc::ptr_eq(&self.hatch_owner, &ready.renderer)
                && ready.owns(source)
                && initial.owns(source),
            "avatar readiness/model/packet owner mismatch"
        );
        ensure!(
            !self.actors.is_empty(),
            "simple overhead foreground must be prepared before detailed activation"
        );
        self.queue.write_buffer(&ready.pose, 0, initial.bytes());
        ready.phone_visible = initial.phone_visible();
        self.detailed_avatar = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn avatar_pose(&mut self, source: &AvatarSource, packet: &AvatarDrawPacket) -> Result<()> {
        #[cfg(not(target_arch="wasm32"))]
        let staged=self.has_source_people_queue();
        let actor = self
            .detailed_avatar
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("detailed avatar not prepared"))?;
        ensure!(
            actor.owns(source) && packet.owns(source),
            "avatar pose owner mismatch"
        );
        #[cfg(windows)]
        if let Some(nr) = self.dlss_nr.as_mut().and_then(|n| n.get_mut().ok()) {
            nr.player_pose(&packet.uniform().body);
        }
        #[cfg(not(target_arch="wasm32"))]
        if staged{
            *actor.staged_pose.lock().expect("actual SELF pose stage")=Some(*packet.uniform());
            actor.phone_visible=packet.phone_visible();self.mark_source_people_dirty();return Ok(());
        }
        self.queue.write_buffer(&actor.pose, 0, packet.bytes());
        actor.phone_visible = packet.phone_visible();
        if self.profiling {
            let mut upload = self.uploads.lock().unwrap();
            upload.0 += packet.upload_bytes() as u64;
            upload.1 += 1;
        }
        Ok(())
    }
    pub fn first_person_avatar(&mut self, active:bool) {
        self.first_person_avatar=active;
    }
    pub fn detailed_avatar_visible(&mut self, visible: bool) -> Result<()> {
        ensure!(
            !visible || self.detailed_avatar.is_some(),
            "detailed avatar not ready"
        );
        self.detailed_avatar_visible = visible;
        Ok(())
    }
    pub fn detailed_avatar_active(&self) -> bool {
        self.detailed_avatar.is_some()
    }
    /// Current prepared SELF claim, including Eye/cockpit fragment hiding.
    /// Overhead/transit release it through the same actual pose publication.
    pub fn detailed_avatar_claimed(&self) -> bool {
        self.detailed_avatar_visible && self.detailed_avatar.is_some()
    }
    pub fn retained_detailed_avatar_buffer_bytes(&self) -> u64 {
        self.detailed_avatar
            .as_ref()
            .map_or(0, ReadyAvatar::buffer_bytes)
    }
    pub fn retained_detailed_avatar_texture_bytes(&self) -> u64 {
        self.detailed_avatar
            .as_ref()
            .map_or(0, ReadyAvatar::texture_bytes)
    }
    pub fn retained_detailed_avatar_bytes(&self) -> u64 {
        self.detailed_avatar
            .as_ref()
            .map_or(0, ReadyAvatar::retained_bytes)
    }
}

/// Exact native foreground coordinator/header and bounded material/image handle
/// construction. Source pixels and the SELF controller have separate owners.
#[cfg(not(target_arch="wasm32"))]
pub fn foreground_cpu_bytes(source:&PreparedAvatar)->usize{
    std::mem::size_of::<ReadyAvatar>()+(source.source.draws.len()+1)*std::mem::size_of::<MaterialDraw>()+2*(source.source.images.len()+1)*std::mem::size_of::<Image>()
}
#[cfg(not(target_arch="wasm32"))]
impl Renderer{
    pub(crate) fn flush_source_foreground_pose(&self)->Result<bool>{
        let Some(actor)=&self.detailed_avatar else{return Ok(false);};
        let mut staged=actor.staged_pose.lock().expect("actual SELF accepted pose stage");
        let Some(pose)=staged.take()else{return Ok(false);};
        self.queue.write_buffer(&actor.pose,0,bytemuck::bytes_of(&pose));
        if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=std::mem::size_of_val(&pose)as u64;u.1+=1;}Ok(true)
    }
}

/// A walker's shadow began a quarter of a metre from the feet: a ground lookup skips
/// everything lower than its lift. The sun map therefore draws the legs raised and
/// brought nearer the sun by what the lookup skips (`sun_shadows::Uniform::set_filter`).
/// A seventh is left out so that the shoes don't shade themselves, and nothing changes
/// from 1.1 m above the feet.
pub(crate) const LEGS:&str="fn sun_legs(clip:vec4<f32>,height:f32)->vec4<f32>{let k=.85*(1.-smoothstep(.1,1.1,height));let skip=SKIP;return clip+camera.view_projection*vec4(0.,skip.y*k,0.,0.)+vec4(0.,0.,skip.x*k,0.);}";
/// The lamps' maps have perspective cameras and biases of their own: they keep `vs_body`.
pub(crate) fn sun_caster(source:String)->Result<String>{
    let at=source.find("@vertex fn vs_body(").context("avatar body vertex stage")?;
    let end=at+source[at..].find("@vertex fn vs_phone(").context("avatar phone vertex stage")?;
    let body=source[at..end].replacen("vs_body(","vs_body_sun(",1);
    // With and without the depth output, which first keeps the position in `clip`.
    let plain="camera.view_projection*world";
    ensure!(body.matches(plain).count()==1,"avatar body clip position");
    let body=body.replace(plain,"sun_legs(camera.view_projection*world,world.y-pose.body.model[3].y)");
    // Without an atmosphere there is no sun map and nothing to make up for.
    let legs=LEGS.replace("SKIP",if source.contains("var<uniform> source_sun_shadow:"){"source_sun_shadow.control.xy"}else{"vec2(0.)"});
    Ok(format!("{source}\n{legs}\n{body}"))
}

#[cfg(test)]
mod sun_tests {
    use super::*;
    fn input(sun:glam::DVec3)->crate::sun_shadows::Input{
        let camera=crate::CameraUniform{eye:[0.,0.,0.,1.],view_projection:glam::Mat4::IDENTITY.to_cols_array_2d()};
        crate::sun_shadows::Input::from_source(camera,FEET.to_array(),90.,55.,1.6,[0.,-1.],(sun*600.).to_array(),[FEET.y;9],0.,1).unwrap()
    }
    const FEET:glam::DVec3=glam::DVec3::new(-3707.67,10.707,-2264.82);
    /// A lookup from `from` metres above the feet, on the ray through a caster at `height`.
    fn shaded(sun:glam::DVec3,from:f64,height:f64,raised:bool)->bool{
        let input=input(sun);
        let map=glam::Mat4::from_cols_array_2d(&input.uniform.matrix).as_dmat4();
        let [bias,lift]=[input.uniform.control[0],input.uniform.control[1]].map(f64::from);
        let caster=FEET+glam::DVec3::Y*height;
        let k=if raised{let t=((height-0.1)/1.).clamp(0.,1.);0.85*(1.-t*t*(3.-2.*t))}else{0.};
        let caster=map.project_point3(caster+glam::DVec3::Y*(lift*k))+glam::DVec3::Z*(bias*k);
        // Where at that height this part of the figure lands in the map.
        let reach=(height+lift*k-lift-from)/sun.y;
        let point=FEET+glam::DVec3::Y*from-glam::DVec3::new(sun.x,0.,sun.z)*reach;
        let seen=map.project_point3(point+glam::DVec3::Y*lift);
        assert!((seen-caster).truncate().length()<2e-5,"the same texel");
        seen.z+bias>caster.z
    }
    #[test]
    fn a_walkers_shadow_starts_at_the_shoes(){
        assert!(crate::shared_atmosphere::layout_entries()[12].visibility.contains(wgpu::ShaderStages::VERTEX),"the raised legs read the lookup's own lift");
        for sun in [glam::DVec3::new(0.008641636889414411,0.8936454069790243,0.4486905489278391),glam::DVec3::new(0.6,0.35,-0.5),glam::DVec3::new(-0.3,0.6,0.7)].map(glam::DVec3::normalize){
            assert!(!shaded(sun,0.,0.15,false),"unraised, shoes cast nothing");
            for height in [0.05,0.1,0.2,0.3,0.5,0.7,0.9,1.2,1.7]{assert!(shaded(sun,0.,height,true),"{height} m at {sun}");}
            // Shoe tops still lie in front of their own caster.
            for height in [0.02,0.05,0.1]{assert!(!shaded(sun,height,height,true));}
        }
    }
    #[test]
    fn only_the_sun_map_raises_the_legs(){
        for atmosphere in [false,true]{
            let family=crate::source_shaders::Family::Avatar;
            let plain=if atmosphere{crate::source_shaders::atmosphere_shader(family)}else{crate::source_shaders::shader(family)}.unwrap();
            let both=sun_caster(plain.clone()).unwrap();
            assert!(both.starts_with(&plain),"the visible figure and the lamps' caster are as before");
            let module=wgpu::naga::front::wgsl::parse_str(&both).unwrap();
            wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&module).unwrap();
            assert!(module.entry_points.iter().any(|e|e.name=="vs_body_sun"));
        }
    }
}
