crate::antialiasing::visit::fields!(Ready; cable_pipeline, opaque, close, panes, glow, pool, banners; owner,samples=>{owner.samples=samples;});
#[path="filtering.rs"]
mod filtering;
use super::{Input,Model,Pool,Glow};
use crate::{Renderer, diagnostics::DrawStats, source_scene::SCENE_FORMAT};
use anyhow::{Context, Result, ensure};
use sop_world::models::street_lamps::Prepared;
use std::{ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
#[path="posts.rs"]
mod posts;
#[path="banners.rs"]
mod banners;
pub use banners::{BannerStatus,Banner,BANNER_CAPACITY,BANNER_CPU_BYTES,BANNER_GPU_ALLOWANCE_BYTES};
pub use posts::{Post,POST_CPU_BYTES,POST_GPU_BYTES,POST_PEAK_BYTES,POST_UPLOAD_BYTES};
pub const MAX_MODELS: usize = 7 * 4000 + 4 * 20;
pub const MAX_POOLS: usize = 6000;
pub const MAX_GLOWS: usize = 8000;
pub const MAX_CABLE_VERTICES: usize = 800 * 2 * 5 * 2;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub cable_vertices: usize,
    pub models: usize,
    pub close: usize,
    pub pools: usize,
    pub high: usize,
    pub glows: usize,
    pub uploads: u64,
    pub frame: u64,
    pub gathers: u64,
    pub on: f32,
    pub shadow_level: u8,
    pub shadow_blocks:usize,pub shadow_source_truncated:usize,pub shadow_uploaded_sequence:u64,
    pub vehicle_pools: usize,
    pub vehicle_glows: usize,
    pub tram_pools: usize,
    pub tram_glows: usize,
    pub prop_pools: usize,
    pub police_spots:usize,
    pub ultra_available:bool,pub ultra_active:bool,pub ultra_depth_passes:u64,pub ultra_atlas_width:u32,
}
/// Whose light pools the bank holds, in the order they are uploaded. The lamplight shadows
/// give every pool a row of their own, so they walk `ALL` with one arm for each: a new kind of
/// light needs a name here, and that does not compile until the shadows know it as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolFamily { Placed, Vehicles, Trams, Props, Police }
impl PoolFamily {
    pub const ALL: [Self; 5] = [Self::Placed, Self::Vehicles, Self::Trams, Self::Props, Self::Police];
}
impl Status {
    /// Pools join the bank here and nowhere else.
    fn add_pools(&mut self, family: PoolFamily, n: usize) {
        self.pools += n;
        match family {
            PoolFamily::Placed => {}
            PoolFamily::Vehicles => self.vehicle_pools += n,
            PoolFamily::Trams => self.tram_pools += n,
            PoolFamily::Props => self.prop_pools += n,
            PoolFamily::Police => self.police_spots += n,
        }
    }
    pub fn pools_of(&self, family: PoolFamily) -> usize {
        match family {
            PoolFamily::Placed => self.pools - self.vehicle_pools - self.tram_pools - self.prop_pools - self.police_spots,
            PoolFamily::Vehicles => self.vehicle_pools,
            PoolFamily::Trams => self.tram_pools,
            PoolFamily::Props => self.prop_pools,
            PoolFamily::Police => self.police_spots,
        }
    }
    /// Whether the lamplight shadows walked the very lists that the bank holds.
    pub fn same_pools(&self, walked: [usize; PoolFamily::ALL.len()]) -> Result<()> {
        for (family, n) in PoolFamily::ALL.into_iter().zip(walked) {
            ensure!(n == self.pools_of(family), "lamp shadows walked {n} light pools of {family:?}, the lamp bank holds {}", self.pools_of(family));
        }
        Ok(())
    }
}
/// lamps.ts modelOf(ON_PARAPET, i): the one lamp model on RIVER_MODEL_LAYER.
pub const PARAPET_MODEL: u8 = 6;
struct Part {
    buffer: wgpu::Buffer,
    vertices: u32,
    close: bool,
    /// The Source model this mesh draws (lamps.ts MODELS index).
    model: u8,
    groups: Vec<sop_world::models::street_lamps::Group>,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    source: Arc<Prepared>,
    parts: Vec<Part>,
    zinc_bytes: u64,
    models: wgpu::Buffer,
    posts:posts::Posts,
    banners:banners::Banners,
    pools: wgpu::Buffer,
    glows: wgpu::Buffer,
    cables: wgpu::Buffer,
    cable_pipeline: crate::antialiasing::Pipeline,
    bind: wgpu::BindGroup,
    pool_binds: [wgpu::BindGroup; 5],
    shadows:crate::lamp_shadows::Upload,
    opaque: crate::antialiasing::Pipeline,
    close: crate::antialiasing::Pipeline,
    panes: crate::antialiasing::Pipeline,
    glow: crate::antialiasing::Pipeline,
    pool: crate::antialiasing::Pipeline,
    ranges: [Range<u32>; sop_world::models::street_lamps::CLOSE_PARTS.len()],
    status: Status,
    vehicle_frame: u64,
    tram_frame: u64,
    prop_pools: Vec<Pool>,
    samples: u32,
}
fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s.find("struct Camera").context("lamp shared prefix")?;
    let avatar = include_str!("../../../../shaders/avatar.wgsl");
    let normal = &avatar[avatar.find("fn world_to_view_normal").unwrap()
        ..avatar.find("@vertex fn vs_body").unwrap()];
    let standard = &avatar
        [avatar.find("fn material_roughness").unwrap()..avatar.find("fn standard_light").unwrap()];
    Ok(format!(
        "{}\n{normal}\n{standard}\n{}",
        s[..at].replace("source_sun_visibility(world,n)","1."),
        include_str!("models.wgsl")
    ))
}
fn entry(
    binding: u32,
    storage: bool,
    bytes: u64,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        count: None,
        ty: wgpu::BindingType::Buffer {
            ty: if storage {
                wgpu::BufferBindingType::Storage { read_only: true }
            } else {
                wgpu::BufferBindingType::Uniform
            },
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(bytes),
        },
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "Cold declarative Source pipeline variants share one bounded builder"
)]
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    vs: &str,
    fs: &str,
    stride: u64,
    attrs: &[wgpu::VertexAttribute],
    mode: u8,
    samples: u32,
) -> crate::antialiasing::Pipeline {
    let vertex = [Some(wgpu::VertexBufferLayout {
        array_stride: stride,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: attrs,
    })];
    crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source lamp model/close/pane/glow"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers: if stride == 0 { &[] } else { &vertex },
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: match mode {
                        1 | 3 => Some(wgpu::BlendState::ALPHA_BLENDING),
                        2 => Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        _ => None,
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: if mode == 3 {
                    wgpu::PrimitiveTopology::LineList
                } else {
                    wgpu::PrimitiveTopology::TriangleList
                },
                // The heads' flat upward glow is Source mirroredGlow, DoubleSide:
                // seen from below (the street, and the wet-street mirror) as well.
                cull_mode: if mode == 2 { None } else { Some(wgpu::Face::Back) },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(mode == 0 || mode == 3),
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
impl Ready {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.shared, &s.token))
                && r.source_scene
                    .as_ref()
                    .is_none_or(|s| s.sample_count() == self.samples
                        && s.profile()
                            == crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost),
            "lamp Renderer/atmosphere/samples retired"
        );
        r.device_loss.check_owner(&r.lighting_owner)
    }
    pub(crate) fn pools(&self, r: &Renderer, encoder: &mut wgpu::CommandEncoder) {
        let maps = &r.shared_atmosphere.as_ref().unwrap().lamps;
        for (layer, t) in maps.textures.iter().enumerate() {
            // The open pool map holds the cached daylight field while the lamps are off.
            if layer == 2 && maps.bounce.is_some() && self.status.on <= 0.005 {
                continue;
            }
            let view = t.create_view(&wgpu::TextureViewDescriptor {mip_level_count:Some(1),..Default::default()});
            let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source low/high/open/near additive pools"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if self.status.on > 0.005 && self.status.pools > 0 {
                if layer==3{if !r.street_lamps.as_ref().is_some_and(|s|s.status.shadow_level>=2){continue;}p.set_viewport(0.,0.,(maps.size/2)as f32,(maps.size/2)as f32,0.,1.);}
                p.set_pipeline(&self.pool);
                p.set_bind_group(0, &self.pool_binds[layer], &[]);
                p.draw(0..6, 0..self.status.pools as u32);
                if layer==3&&self.status.shadow_level==3{p.set_viewport((maps.size/2)as f32,0.,(maps.size/2)as f32,(maps.size/2)as f32,0.,1.);p.set_bind_group(0,&self.pool_binds[4],&[]);p.draw(0..6,0..3);}
            }
        }
    }
    pub(crate) fn draw_banner_sun_shadow<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats){self.banners.draw_sun_shadow(p,stats);}
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        transparent: bool,
    ) {
        self.draw_layer(p, stats, transparent, false);
    }
    /// Source MIRROR_LAYER only (lamps.ts): the lamp models with their close
    /// lanterns and panes (closeLanterns copies the layers), knocked-down
    /// posts (the same model meshes) and the heads' glows. Banners and the
    /// hung cables are not mirrored.
    pub(crate) fn draw_mirrored<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        transparent: bool,
    ) {
        self.draw_layer(p, stats, transparent, true);
    }
    /// Source RIVER_MODEL_LAYER (lamps.ts): only models[ON_PARAPET], far and
    /// its close lanterns (CloseLanterns copies the layer mask), opaque or
    /// panes. Fallen posts are other models natively; glows, banners and
    /// cables are not on that layer.
    pub(crate) fn draw_river<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        transparent: bool,
    ) {
        p.set_bind_group(1, &self.bind, &[]);
        for (part, range) in self.parts.iter().zip(&self.ranges) {
            if part.model != PARAPET_MODEL || range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, part.buffer.slice(..));
            if part.close {
                for g in part.groups.iter().filter(|g| (g.material == 1) == transparent) {
                    p.set_pipeline(if transparent { &self.panes } else { &self.close });
                    p.draw(g.start..g.start + g.count, range.clone());
                    stats.street_lamp_draws += 1;
                    stats.triangles += u64::from(g.count) * u64::from(range.end - range.start) / 3;
                }
            } else if !transparent {
                p.set_pipeline(&self.opaque);
                p.draw(0..part.vertices, range.clone());
                stats.street_lamp_draws += 1;
                stats.triangles += u64::from(part.vertices) * u64::from(range.end - range.start) / 3;
            }
        }
    }
    fn draw_layer<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats,transparent:bool,mirror:bool){self.draw_layer_with(p,stats,transparent,mirror,None);}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn draw_probe<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats,transparent:bool,pipelines:[&'a wgpu::RenderPipeline;3]){self.draw_layer_with(p,stats,transparent,true,Some(pipelines));}
    fn draw_layer_with<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        transparent: bool,
        mirror: bool,
        probe:Option<[&'a wgpu::RenderPipeline;3]>,
    ) {
        let opaque:&wgpu::RenderPipeline=probe.map_or(&self.opaque,|p|p[0]);let close:&wgpu::RenderPipeline=probe.map_or(&self.close,|p|p[1]);let panes:&wgpu::RenderPipeline=probe.map_or(&self.panes,|p|p[2]);
        p.set_bind_group(1, &self.bind, &[]);
        for (part, range) in self.parts.iter().zip(&self.ranges) {
            if range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, part.buffer.slice(..));
            if part.close {
                for g in &part.groups {
                    if (g.material == 1) != transparent {
                        continue;
                    }
                    p.set_pipeline(if transparent {
                        panes
                    } else {
                        close
                    });
                    p.draw(g.start..g.start + g.count, range.clone());
                    stats.street_lamp_draws += 1;
                    stats.triangles += u64::from(g.count) * u64::from(range.end - range.start) / 3;
                }
            } else if !transparent {
                p.set_pipeline(opaque);
                p.draw(0..part.vertices, range.clone());
                stats.street_lamp_draws += 1;
                stats.triangles +=
                    u64::from(part.vertices) * u64::from(range.end - range.start) / 3;
            }
        }
        if !transparent {
            self.posts.draw(self,p,stats,opaque);
            if !mirror {
                self.banners.draw(p,stats);
            }
            stats.street_lamp_models += self.status.models as u64;
            stats.street_lamp_close += self.status.close as u64;
        }
        if transparent && !mirror && self.status.cable_vertices > 0 {
            p.set_pipeline(&self.cable_pipeline);
            p.set_vertex_buffer(0, self.cables.slice(..));
            p.draw(0..self.status.cable_vertices as u32, 0..1);
            stats.street_lamp_draws += 1;
            stats.street_lamp_cable_segments += (self.status.cable_vertices / 2) as u64;
        }
        if probe.is_none() && transparent && self.status.on > 0.005 && self.status.glows > 0 {
            p.set_pipeline(&self.glow);
            p.draw(0..6, 0..self.status.glows as u32);
            stats.street_lamp_draws += 1;
            stats.street_lamp_glows += self.status.glows as u64;
            stats.triangles += 2 * self.status.glows as u64;
        }
    }
}
pub struct PostPublication<'a>{ready:&'a mut Ready,token:usize}
impl PostPublication<'_>{pub fn publish(self){self.ready.posts.publish(self.token);}}
impl Renderer {
    pub fn prepare_street_lamp_posts(&mut self,source:&Prepared,rows:&[Post])->Result<PostPublication<'_>>{
        let ready=self.street_lamps.as_ref().context("lamp post GPU bank preparing")?;ready.check(self)?;ensure!(ready.source.identity().same(&source.identity()),"lamp post current Source model owner");
        let ready=self.street_lamps.as_mut().unwrap();let token=ready.posts.prepare(source,rows)?;Ok(PostPublication{ready,token})
    }
    pub(crate) fn flush_street_lamp_posts(&self)->Result<()>{if let Some(ready)=&self.street_lamps{ready.check(self)?;let(bytes,calls)=ready.posts.flush(&self.queue)?;if self.profiling{let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}}Ok(())}

    pub async fn prepare_street_lamps(
        &mut self,
        source: Arc<Prepared>,
        banner_source:Arc<sop_world::models::lamp_banners::Prepared>,
        samples: u32,
    ) -> Result<()> {
        ensure!(
            self.street_lamps.is_none() && [1, 2, 4, 8].contains(&samples),
            "lamp duplicate/sample profile"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("lamp actual atmosphere missing")?;
        let zinc_quote = self.picture_quote([512,512], true)?;
        let bytes =
            (MAX_MODELS * 64 + MAX_POOLS * 48 + MAX_GLOWS * 32 + MAX_CABLE_VERTICES * 12) as u64;
        ensure!(
            bytes + zinc_quote.texture_bytes + zinc_quote.queue_bytes + source.gpu_bytes() as u64 + 32 + POST_PEAK_BYTES <= 8 * 1024 * 1024,
            "lamp shared geometry/buffer envelope"
        );
        let l = self.device.limits();
        ensure!(
            l.max_storage_buffers_per_shader_stage >= 3
                && l.max_storage_buffer_binding_size >= (MAX_MODELS * 64) as u64
                && l.max_buffer_size >= bytes
                && l.max_vertex_buffer_array_stride >= 44,
            "lamp fixed retained hardware envelope"
        );
        let mut pixels = image::load_from_memory_with_format(
            include_bytes!("../../../../../public/galvanised.webp"), image::ImageFormat::WebP
        )?.into_rgba8();
        ensure!(pixels.dimensions() == (512,512), "Source zinc texture size");
        image::imageops::flip_vertical_in_place(&mut pixels);
        let zinc = self.picture(pixels.as_raw(), [512,512], true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let buffer = |label, size| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let models = buffer("Source lamp matrices fixed", (MAX_MODELS * 64) as u64);
        let pools = buffer("Source lamp pools fixed", (MAX_POOLS * 48) as u64);
        let glows = buffer("Source lamp glows fixed", (MAX_GLOWS * 32) as u64);
        let cables = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source hung cable lines fixed"),
            size: (MAX_CABLE_VERTICES * 12) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = zinc.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let zinc_view = &texture.create_view(&Default::default());
        let zinc_sampler = &self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source weathered zinc"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source lamp arrays"),
                entries: &[
                    entry(0, true, 64, wgpu::ShaderStages::VERTEX),
                    entry(1, true, 32, wgpu::ShaderStages::VERTEX),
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
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source lamp arrays"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: models.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: glows.as_entire_binding(),
                },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(zinc_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(zinc_sampler) },
            ],
        });
        let posts=posts::Posts::new(&self.device,&layout,&glows,zinc_view,zinc_sampler);
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lamp empty2"),
                entries: &[],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source lamp HDR complete shared layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source lamp worn/standard/panes/glows"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },self.shadow_quality());
        const A: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        const C: [wgpu::VertexAttribute; 4] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        use crate::antialiasing::street_variants;
        let ([opaque,close,panes,glow,cable_pipeline],workers)=street_variants::prepare(self,|slot|match slot {
            0 => pipeline(
            self, &module, &pl, "vs_model", "fs_model", 36, &A, 0, samples,
        ),
            1 => pipeline(
            self, &module, &pl, "vs_close", "fs_close", 44, &C, 0, samples,
        ),
            2 => pipeline(
            self, &module, &pl, "vs_close", "fs_panes", 44, &C, 1, samples,
        ),
            3 => pipeline(self, &module, &pl, "vs_glow", "fs_glow", 0, &[], 2, samples),
            4 => pipeline(
            self,
            &module,
            &pl,
            "vs_cable",
            "fs_cable",
            12,
            &wgpu::vertex_attr_array![0=>Float32x3],
            3,
            samples,
        ),
            _=>unreachable!(),
        },street_variants::pop);
        let pool_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source pool independent attachments layout"),
                entries: &[
                    entry(0, false, super::UNIFORM_BYTES, wgpu::ShaderStages::VERTEX_FRAGMENT),
                    entry(1, true, 48, wgpu::ShaderStages::VERTEX),
                    entry(2, false, 16, wgpu::ShaderStages::VERTEX_FRAGMENT),
                    entry(3,true,32,wgpu::ShaderStages::FRAGMENT),
                    entry(4,true,48,wgpu::ShaderStages::VERTEX),
                ],
            });
        let pool_binds = std::array::from_fn(|layer| {
            let layer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Source low/high layer"),
                    contents: bytemuck::cast_slice(&[layer as u32, 0, 0, 0]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source pool no attachment-as-sampler alias"),
                layout: &pool_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: shared.lamps.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: pools.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: layer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry{binding:3,resource:shared.lamps.blocks.as_entire_binding()},
                    wgpu::BindGroupEntry{binding:4,resource:shared.lamps.picks.as_entire_binding()},
                ],
            })
        });
        let pool_pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source pool map-only"),
                bind_group_layouts: &[Some(&pool_layout)],
                immediate_size: 0,
            });
        let pool_module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source authored pool occlusion0..3"),
                source: wgpu::ShaderSource::Wgsl(pool_shader().into()),
            },self.shadow_quality());
        // Same one-sample low/high/open/near maps through AA edits/recovery.
        // This RGBA16F auxiliary pass is not the primary Source colour target.
        let pool = crate::antialiasing::create_fixed(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source additive RGBA16F pools"),
                layout: Some(&pool_pl),
                vertex: wgpu::VertexState {
                    module: &pool_module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &pool_module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let parts = source
            .meshes()
            .iter()
            .map(|m| Part {
                buffer: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Canonical Source lamp geometry"),
                        contents: m.bytes(),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                vertices: m.info.vertices as u32,
                close: m.info.close,
                model: m.info.model,
                groups: m.info.groups.clone(),
            })
            .collect();
        let banners=banners::Banners::prepare(self,&models,&shared.layout,banner_source,samples)?;
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        for worker in workers{worker.await?;}
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source lamp preparation {validation:?} {oom:?}"
        );
        self.street_lamps = Some(Ready {
            zinc_bytes: zinc_quote.texture_bytes,
            owner: Arc::clone(&self.lighting_owner),
            shared: Arc::clone(&shared.token),
            source,
            parts,
            models,
            posts,
            banners,
            pools,
            glows,
            cables,
            cable_pipeline,
            bind,
            pool_binds,shadows:crate::lamp_shadows::Upload::new()?,
            opaque,
            close,
            panes,
            glow,
            pool,
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
            vehicle_frame: 0,
            tram_frame: 0,
            prop_pools: Vec::new(),
            samples,
        });
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One retained upload uses the authenticated model bank, bounded instance families and gather serial"
    )]
    pub fn update_street_lamps(
        &mut self,
        source: &Prepared,
        models: &[Model],
        counts: [u32; sop_world::models::street_lamps::CLOSE_PARTS.len()],
        pools: &[Pool],
        glows: &[Glow],
        cables: &[[f32; 3]],
        banners:&[Banner],
        input: Input,
        gather: u64,
    ) -> Result<()> {
        let s = self
            .street_lamps
            .as_ref()
            .context("lamp GPU bank missing")?;
        s.check(self)?;
        ensure!(
            s.source.identity().same(&source.identity())
                && models.len() <= MAX_MODELS
                && pools.len() <= MAX_POOLS
                && glows.len() <= MAX_GLOWS
                && cables.len() <= MAX_CABLE_VERTICES
                && cables.len().is_multiple_of(2)
                && counts.iter().map(|&n| n as usize).sum::<usize>() == models.len(),
            "lamp whole source packet/caps"
        );
        ensure!(
            source
                .meshes()
                .iter()
                .zip(counts)
                .all(|(m, n)| n <= if m.info.close { 20 } else { 4000 })
                && source
                    .meshes()
                    .iter()
                    .zip(counts)
                    .filter(|(m, _)| m.info.close)
                    .map(|(_, n)| n)
                    .sum::<u32>()
                    <= 20,
            "Source lamp per-model/total close caps"
        );
        ensure!(
            bytemuck::cast_slice::<Model, f32>(models)
                .iter()
                .chain(bytemuck::cast_slice::<Pool, f32>(pools))
                .chain(bytemuck::cast_slice::<Glow, f32>(glows))
                .chain(cables.iter().flatten())
                .all(|v| v.is_finite()),
            "lamp finite packet"
        );
        ensure!(
            source.meshes().iter().zip(counts).flat_map(|(mesh, n)| {
                std::iter::repeat_n(&mesh.info, n as usize)
            }).zip(models).all(|(info, p)| {
                let m = p.matrix;
                // The shader reads the last row as RGB for close electric
                // fixtures. Only pole height scales under a deck.
                let optics = [m[0][3], m[1][3], m[2][3]];
                let distant_lens = !info.close && matches!(info.model, 0 | 5) && optics != [0.; 3];
                let valid = if distant_lens || (info.close && matches!(info.model, 0 | 4 | 5 | 7)) {
                    ["WARM", "SODIUM", "NEUTRAL"].iter().any(|key| {
                        source.metadata().palette.get(*key).is_some_and(|c| c.map(|v| v as f32) == optics)
                    })
                } else {
                    optics == [0.; 3]
                };
                valid && m[3][3] == 1.
                    && m[1][0] == 0. && m[1][2] == 0.
                    && m[1][1] > 0. && m[1][1] <= 1.
                    && m[0][1] == 0.
                    && m[2][1] == 0.
                    && (m[0][0] * m[0][0] + m[0][2] * m[0][2] - 1.).abs() < 1e-5
                    && (m[0][0] - m[2][2]).abs() < 1e-5
                    && (m[0][2] + m[2][0]).abs() < 1e-5
            }) && pools.iter().all(|p| [0., 2., 8., 10.].contains(&p.at[3])
                && p.shape[2] > 0.
                && p.shape[2] <= 32.
                && p.shape[3] > 0.
                && p.shape[3] <= 32.
                && p.colour.iter().all(|&v| (0. ..=8.).contains(&v)))
                && glows.iter().all(|p| p.at[3] > 0.
                    && p.at[3] <= 4.
                    && p.colour.iter().all(|&v| (0. ..=2.).contains(&v))),
            "lamp genuine standing/pool/halo domains"
        );
        s.banners.validate(banners,source,counts,models.len())?;
        let frame = s
            .status
            .frame
            .checked_add(1)
            .context("lamp frame overflow")?;
        ensure!(
            gather > 0 && gather >= s.status.gathers,
            "lamp ordered gather packet"
        );
        let geometry_changed = gather != s.status.gathers;
        let s = self.street_lamps.as_mut().unwrap();
        let mut first = 0;
        for (range, n) in s.ranges.iter_mut().zip(counts) {
            *range = first..first + n;
            first += n;
        }
        let mut bytes = 0;
        let mut calls = 0;
        for (buffer, data) in [
            (&s.models, bytemuck::cast_slice(models)),
            (&s.pools, bytemuck::cast_slice(pools)),
            (&s.glows, bytemuck::cast_slice(glows)),
            (&s.cables, bytemuck::cast_slice(cables)),
        ] {
            if !data.is_empty() && (geometry_changed || std::ptr::eq(buffer, &s.pools)) {
                self.queue.write_buffer(buffer, 0, data);
                bytes += data.len() as u64;
                calls += 1;
            }
        }
        s.banners.update(&self.queue,banners,gather);
        if input.uniform.control[1] > 0.005 && let Some(a) = self.shared_atmosphere.as_mut() {
            a.lamps.bounce = None;
        }
        s.status = Status {
            police_spots:0,ultra_available:false,ultra_active:false,ultra_depth_passes:0,ultra_atlas_width:1,
            cable_vertices: cables.len(),
            models: models.len(),
            close: source
                .meshes()
                .iter()
                .zip(counts)
                .filter(|(m, _)| m.info.close)
                .map(|(_, n)| n as usize)
                .sum(),
            pools: pools.len(),
            high: pools.iter().filter(|p| p.at[3] % 4. >= 2.).count(),
            glows: glows.len(),
            uploads: bytes,
            frame,
            gathers: gather,
            on: input.uniform.control[1],
            shadow_level: 0,shadow_blocks:0,shadow_source_truncated:0,shadow_uploaded_sequence:0,
            vehicle_pools: 0,
            vehicle_glows: 0,
            tram_pools: 0,
            prop_pools: 0,
            tram_glows: 0,
        };
        self.record_upload(bytes, calls);
        Ok(())
    }
    /// Read-only admission for the late tail. A recreated bank has no base
    /// frame, and an already composed base cannot accept a second tail.
    pub fn street_lamp_vehicle_base_ready(&self, source: &Prepared) -> Result<bool> {
        let Some(s) = &self.street_lamps else { return Ok(false) };
        s.check(self)?;
        ensure!(s.source.identity().same(&source.identity()), "vehicle light actual base source");
        Ok(s.status.frame > 0 && s.vehicle_frame != s.status.frame)
    }
    /// Dynamic Source CoreCar tail of the same accepted base frame. Static
    /// markers remain gather-only; only these actual active subranges upload.
    pub fn append_vehicle_lights(
        &mut self,
        source: &Prepared,
        pools: &[Pool],
        glows: &[Glow],
    ) -> Result<()> {
        let s = self
            .street_lamps
            .as_ref()
            .context("vehicle light base bank missing")?;
        s.check(self)?;
        ensure!(
            s.source.identity().same(&source.identity())
                && s.status.frame > 0
                && s.vehicle_frame != s.status.frame,
            "vehicle light owner/current single base frame"
        );
        ensure!(
            s.status.pools + pools.len() <= MAX_POOLS && s.status.glows + glows.len() <= MAX_GLOWS,
            "Source combined vehicle pool/glow cap"
        );
        ensure!(
            bytemuck::cast_slice::<Pool, f32>(pools)
                .iter()
                .chain(bytemuck::cast_slice::<Glow, f32>(glows))
                .all(|v| v.is_finite()),
            "finite vehicle lights"
        );
        ensure!(
            pools.iter().all(vehicle_pool)
                && glows.iter().all(|g| g.at[3] > 0.
                    && g.at[3] <= 4.
                    && g.colour.iter().all(|v| (0. ..=2.).contains(v))),
            "Source vehicle beam/marker domains"
        );
        let s = self.street_lamps.as_mut().unwrap();
        if !pools.is_empty() {
            self.queue.write_buffer(
                &s.pools,
                (s.status.pools * 48) as u64,
                bytemuck::cast_slice(pools),
            );
        }
        if !glows.is_empty() {
            self.queue.write_buffer(
                &s.glows,
                (s.status.glows * 32) as u64,
                bytemuck::cast_slice(glows),
            );
        }
        s.status.add_pools(PoolFamily::Vehicles, pools.len());
        s.status.glows += glows.len();
        s.status.high += pools.iter().filter(|p| p.at[3] >= 2.).count();
        s.status.vehicle_glows = glows.len();
        s.status.uploads += (pools.len() * 48 + glows.len() * 32) as u64;
        s.vehicle_frame = s.status.frame;
        self.record_upload((pools.len() * 48 + glows.len() * 32) as u64,
            u64::from(!pools.is_empty()) + u64::from(!glows.is_empty()));
        Ok(())
    }
    /// Source tram tail of the same accepted frame, strictly after CoreCar pools.
    pub fn append_tram_lights(&mut self, source:&Prepared, pools:&[Pool], glows:&[Glow])->Result<()> {
        let s=self.street_lamps.as_ref().context("tram light base bank missing")?;
        s.check(self)?;
        ensure!(s.source.identity().same(&source.identity()) && s.status.frame>0
            && s.vehicle_frame==s.status.frame && s.tram_frame!=s.status.frame,
            "tram light owner/current CoreCar frame");
        ensure!(s.status.pools+pools.len()<=MAX_POOLS && s.status.glows+glows.len()<=MAX_GLOWS,"Source combined tram pool/glow cap");
        ensure!(bytemuck::cast_slice::<Pool,f32>(pools).iter().chain(bytemuck::cast_slice::<Glow,f32>(glows)).all(|v|v.is_finite()),"finite tram lights");
        ensure!(pools.iter().all(|p|[0.,1.,2.,3.].contains(&p.at[3]) && p.shape[2]>0. && p.shape[2]<=32.
            && p.shape[3]>0. && p.shape[3]<=8. && p.colour.iter().all(|v|(0. ..=8.).contains(v)))
            && glows.iter().all(|g|g.at[3]==1. && g.colour.iter().all(|v|(0. ..=2.).contains(v))),"Source tram pool/marker domains");
        let s=self.street_lamps.as_mut().unwrap();
        if !pools.is_empty(){self.queue.write_buffer(&s.pools,(s.status.pools*48)as u64,bytemuck::cast_slice(pools));}
        if !glows.is_empty(){self.queue.write_buffer(&s.glows,(s.status.glows*32)as u64,bytemuck::cast_slice(glows));}
        s.status.add_pools(PoolFamily::Trams,pools.len());s.status.glows+=glows.len();s.status.high+=pools.iter().filter(|p|p.at[3]>=2.).count();
        s.status.tram_glows=glows.len();s.status.uploads+=(pools.len()*48+glows.len()*32)as u64;
        s.tram_frame=s.status.frame;
        self.record_upload((pools.len() * 48 + glows.len() * 32) as u64,
            u64::from(!pools.is_empty()) + u64::from(!glows.is_empty()));
        Ok(())
    }
    /// Backlit posters, columns and shelter prints of the furniture frame drawn last.
    /// They stand still, so a frame's delay does not show. They take the room that is left.
    /// The lamplight shadows count every pool, so they read this frame's list back.
    pub fn append_prop_lights(&mut self, source: &Prepared) -> Result<()> {
        let s = self.street_lamps.as_mut().context("prop light base")?;
        ensure!(s.source.identity().same(&source.identity()) && s.tram_frame == s.status.frame, "prop light frame");
        let lights = self.furniture_bins.as_ref().map_or(&[][..], |b| b.prop_lights());
        let lights = &lights[..lights.len().min((MAX_POOLS - 1).saturating_sub(s.status.pools))];
        s.prop_pools.clear();
        s.prop_pools.extend_from_slice(lights);
        if !lights.is_empty() {
            self.queue.write_buffer(&s.pools, (s.status.pools * 48) as u64, bytemuck::cast_slice(lights));
            s.status.add_pools(PoolFamily::Props, lights.len());
            s.status.uploads += (lights.len() * 48) as u64;
        }
        Ok(())
    }
    pub fn prop_light_pools(&self) -> &[Pool] {
        self.street_lamps.as_ref().map_or(&[], |s| &s.prop_pools)
    }
    /// One actual watching helicopter's Source kind-4 pool, after the same
    /// frame's car/tram gathers. No kinematic car, light clock or physics body.
    pub fn append_police_searchlight(&mut self,source:&Prepared,spot:Option<crate::police_air::Spot>)->Result<()>{
        let s=self.street_lamps.as_ref().context("police searchlight base")?;s.check(self)?;
        ensure!(s.source.identity().same(&source.identity())&&s.status.frame>0&&s.tram_frame==s.status.frame&&s.status.police_spots==0,"police searchlight current frame/owner");
        let Some(spot)=spot else{return Ok(());};
        ensure!(spot.origin.into_iter().chain(spot.target).all(f64::is_finite)&&s.status.pools<MAX_POOLS,"actual police searchlight bounds/capacity");
        let pool=police_searchlight_pool(spot)?;
        let s=self.street_lamps.as_mut().unwrap();self.queue.write_buffer(&s.pools,(s.status.pools*48)as u64,bytemuck::bytes_of(&pool));s.status.add_pools(PoolFamily::Police,1);s.status.uploads+=48;
        self.record_upload(48, 1);
        Ok(())
    }
    pub fn original_hatch_light_mount(
        &self,
        source: &sop_world::models::PreparedHatch,
    ) -> Result<Option<sop_world::models::headlights::Mount>> {
        let Some(h) = &self.hatch else {
            return Ok(None);
        };
        ensure!(
            h.owns(&source.model),
            "headlight original Hatch model identity"
        );
        if !self.original_hatch_visible || !h.pose_ready() {
            return Ok(None);
        }
        Ok(Some(sop_world::models::headlights::Mount::fitted(
            source.fittings.headlamp,
        )?))
    }
    pub fn street_lamps_ready(&self) -> bool {
        self.street_lamps.is_some()
    }
    pub fn banner_season(&self,day:f64){
        if let Some(bank)=&self.street_lamps{bank.banners.phase.store(sop_world::models::lamp_banners::phase(day),std::sync::atomic::Ordering::Relaxed);}
    }
    pub fn street_banner_status(&self)->Option<BannerStatus>{self.street_lamps.as_ref().map(|s|s.banners.status())}
    pub fn street_lamp_status(&self) -> Option<Status> {
        self.street_lamps.as_ref().map(|s| {let mut status=s.status;status.shadow_uploaded_sequence=s.shadows.flushed();if let Some(a)=&self.shared_atmosphere{let c=&a.lamps.close;status.ultra_available=c.available;status.ultra_active=c.active();status.ultra_depth_passes=c.passes.load(std::sync::atomic::Ordering::Relaxed);status.ultra_atlas_width=if c.available{6144}else{1};}status})
    }
    pub fn street_lamp_gpu_bytes(&self) -> u64 {
        self.street_lamps.as_ref().map_or(0, |s| {
            s.zinc_bytes+POST_GPU_BYTES+s.source.gpu_bytes() as u64
                + (MAX_MODELS * 64 + MAX_POOLS * 48 + MAX_GLOWS * 32 + MAX_CABLE_VERTICES * 12 + 32)
                    as u64
        })
    }
    pub fn street_lamp_cpu_bytes(&self) -> usize {
        self.street_lamps.as_ref().map_or(0, |s| {
            std::mem::size_of::<Ready>()
                + s.parts.capacity() * std::mem::size_of::<Part>()
                + s.parts
                    .iter()
                    .map(|p| {
                        p.groups.capacity()
                            * std::mem::size_of::<sop_world::models::street_lamps::Group>()
                    })
                    .sum::<usize>()
        })
    }
}


impl Renderer{
 #[allow(clippy::too_many_arguments,reason="Current pool-frame plus real map/epoch ownership witness")]
 pub fn stage_street_lamp_shadows(&mut self,source:&Prepared,blocks:&[crate::lamp_shadows::Block],picks:&[crate::lamp_shadows::Pick],truncated:usize,level:u8,epoch:u32,map:&Arc<sop_world::MapIndex>)->Result<()>{
  self.shared_atmosphere.as_ref().context("Source Ultra atmosphere owner")?.lamps.close.set_owner(epoch,map);
  ensure!(level<=3,"Source lamplight shadow level");let s=self.street_lamps.as_ref().context("Source lamplight model owner")?;s.check(self)?;ensure!(std::ptr::eq(s.source.as_ref(),source)&&picks.len()==s.status.pools&&s.vehicle_frame==s.status.frame&&s.tram_frame==s.status.frame,"Source lamplight same pool/model owner");let s=self.street_lamps.as_mut().unwrap();s.shadows.stage(blocks,picks,[s.status.frame,s.vehicle_frame,s.tram_frame])?;s.status.shadow_blocks=s.shadows.count();s.status.shadow_source_truncated=truncated;s.status.shadow_level=level;Ok(())
 }
 pub(crate) fn check_street_lamp_shadows(&self,level:f32)->Result<()>{let s=self.street_lamps.as_ref().context("Source lamplight current bank")?;ensure!(level==f32::from(s.status.shadow_level)&&s.shadows.current([s.status.frame,s.vehicle_frame,s.tram_frame],s.status.pools),"Source lamplight current pool/vehicle/tram frame mismatch");Ok(())}
 pub(crate) fn flush_street_lamp_shadows(&self)->(u64,u64){self.street_lamps.as_ref().map_or((0,0),|s|s.shadows.flush(&self.queue,&self.shared_atmosphere.as_ref().unwrap().lamps))}
}

pub fn police_searchlight_pool(spot:crate::police_air::Spot)->Result<Pool>{ensure!(spot.origin.into_iter().chain(spot.target).all(f64::is_finite),"Source searchlight actual pose");fn linear(v:f64)->f32{if v<=0.04045{(v/12.92)as f32}else{((v+0.055)/1.055).powf(2.4)as f32}}let out=Pool{at:[spot.target[0]as f32,-spot.target[1]as f32,spot.target[2]as f32,4.],shape:[(spot.origin[0]-spot.target[0])as f32,-(spot.origin[1]-spot.target[1])as f32,9.,9.],colour:[2.4,linear(243./255.)*2.4,linear(214./255.)*2.4,(spot.origin[2]-spot.target[2])as f32]};ensure!(out.at.into_iter().chain(out.shape).chain(out.colour).all(f32::is_finite),"Source searchlight f32");Ok(out)}

fn vehicle_pool(p:&Pool)->bool {
    let [x,y,length,width]=p.shape;
    let valid=match p.at[3] {
        1. | 3. => length>0. && length<=32. && width>0. && width<=8.,
        0. | 2. => x==1. && y==0. && length==width && [14.,18.,19.,24.].contains(&length)
            && p.colour[3]>0. && p.colour[..3].iter().all(|v| *v<=2.02),
        _=>false,
    };
    valid && p.colour.iter().all(|v|(0. ..=8.).contains(v))
}

#[test]
fn roof_spill_is_radial_and_does_not_expand_beam_limits(){
    let mut p=Pool{at:[0.,0.,0.,2.],shape:[1.,0.,24.,24.],colour:[0.12,0.38,2.02,2.]};
    assert!(vehicle_pool(&p));
    for kind in [1.,3.,4.,8.] {p.at[3]=kind;assert!(!vehicle_pool(&p));}
    p.at[3]=0.;
    for shape in [[1.,0.,14.,14.],[1.,0.,18.,18.],[1.,0.,19.,19.]] {p.shape=shape;assert!(vehicle_pool(&p));}
    for shape in [[1.,0.,24.,14.],[1.,0.,25.,25.],[0.,1.,18.,18.]] {p.shape=shape;assert!(!vehicle_pool(&p));}
}

fn pool_shader() -> String { format!("{}\n{}",include_str!("pools.wgsl"),include_str!("shadow_cover.wgsl")) }

#[cfg(test)]
mod tests {
    #[test]
    fn lamp_shadows_must_walk_every_list_that_the_bank_holds() {
        use super::{PoolFamily, Status};
        let mut bank = Status { pools: 3, ..Default::default() };
        for (i, family) in PoolFamily::ALL.into_iter().enumerate().skip(1) {
            bank.add_pools(family, i + 3);
        }
        let all = [3, 4, 5, 6, 7];
        assert_eq!(PoolFamily::ALL.map(|f| bank.pools_of(f)), all);
        assert_eq!(bank.pools, all.iter().sum::<usize>());
        bank.same_pools(all).unwrap();
        for i in 0..all.len() {
            let mut walked = all;
            walked[i] = 0;
            assert!(bank.same_pools(walked).unwrap_err().to_string().contains(&format!("{:?}", PoolFamily::ALL[i])));
        }
        // The same number in all, from other lists.
        assert!(bank.same_pools([3, 4, 6, 5, 7]).is_err());
        // No light gets into the bank without its family.
        let code: String = include_str!("bank.rs").split("mod tests {").next().unwrap().split_whitespace().collect();
        assert_eq!(code.matches(".pools+=").count(), 1, "only add_pools may count pools");
    }
    use wgpu::naga;
    #[test]
    fn posed_lamp_subtraction_clamps_before_wall_rolloff() {
        // A posed sample can remove more than the independently filtered pool:
        // signed light near -.85 makes the wall rolloff singular and reverses it.
        // Source lampLight uses max(l.rgb + change, 0) before that rolloff.
        let rolloff = |c: f32| c / (1. + c / 0.85);
        assert!(rolloff(-0.9) > 10., "unclamped negative light becomes bright");
        for residual in [-0.9_f32, -0.85, -0.8, 0., 0.2, 1.8] {
            let light = rolloff(residual.max(0.));
            assert!(light.is_finite() && (0.0..0.85).contains(&light));
            if residual <= 0. { assert_eq!(light, 0.); }
        }
        let clamp = "return SourceLampLow(vec4(max(l.rgb,vec3(0.)),l.a),reference);";
        for shader in [crate::street_lamps::WGSL, crate::mist_sheets::WGSL] {
            assert!(shader.contains(clamp), "actual receiver lost Source nonnegative light");
            assert!(shader.find(clamp).unwrap() < shader.find("fn source_lamp_from").unwrap());
        }
    }
    #[test]
    fn source_lamp_shaders_validate() {
        for s in [
            super::shader().unwrap(),
            super::pool_shader(),
            crate::native_windows::sun_shader(),
            crate::mist_sheets::WGSL.to_owned(),
        ] {
            let m = naga::front::wgsl::parse_str(&s).unwrap();
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&m)
            .unwrap();
        }
    }
}

#[cfg(not(target_arch="wasm32"))]
impl Ready{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;3]{[&self.opaque,&self.close,&self.panes]}}
