//! Authenticated Source traffic/direction art and original 44-byte vertices.
//! Tile geometry is independent of the selected local rigid-post union.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
pub(crate) mod filtering;
mod actor_upload;
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::{
    Vertex,
    models::road_signs::Image,
    streaming::Ticket,
    traffic_signs::{Prepared, post::Post},
};
use std::{
    mem::size_of,
    ops::Range,
    sync::{Arc, Weak},
    time::Duration,
};
use wgpu::util::DeviceExt;
pub type PostPose = (Arc<Post>, bool, [[f32; 4]; 4]);
pub const PAGES: usize = 51;
// The last retained sign still needs its own rigid draw on a return trip.
pub const ACTORS: usize = 128;
pub const CPU_BYTES: usize = 128 * 1024;
// Slot zero is the standing tile mesh. Detached actors use first_instance i + 1.
const MODEL_SLOTS: usize = ACTORS + 1;
pub const MODEL_UPLOAD_BYTES: usize = size_of::<[[[f32; 4]; 4]; MODEL_SLOTS]>();
const MODELS_BYTES: u64 = MODEL_UPLOAD_BYTES as u64;
fn standing_models() -> [[[f32; 4]; 4]; MODEL_SLOTS] {
    [glam::Mat4::IDENTITY.to_cols_array_2d(); MODEL_SLOTS]
}
/// New sign images are the same immutable decoded mip sources as on
/// the synchronous path. Reserve the complete chain and the black fallback
/// for every atlas that has no separate emissive picture.
fn atlas_copy_bytes(base: &Image, emissive: Option<&Image>) -> Result<usize> {
    let bytes = base.gpu_bytes().checked_add(emissive.map_or(4, Image::gpu_bytes))
        .context("sign atlas copy size")?;
    Ok(usize::try_from(bytes)?)
}
#[cfg(test)]
#[test]
fn atlas_credit_includes_both_mip_chains_or_black_texel() {
    use sop_world::models::road_signs::Role;
    let image = |role| Image { role, width: 7, height: 5, rgba: vec![0;7*5*4] };
    let base = image(Role::Base);
    let emission = image(Role::Emissive);
    let direction = image(Role::Direction);
    let chain = 4 * (7*5 + 3*2 + 1);
    assert_eq!(atlas_copy_bytes(&base,Some(&emission)).unwrap(),2*chain);
    assert_eq!(atlas_copy_bytes(&direction,None).unwrap(),chain+4);
}

struct Atlas {
    source: [u8; 32],
    ids: Vec<u32>,
    _base: wgpu::Texture,
    _emissive: wgpu::Texture,
    bind: wgpu::BindGroup,
    bytes: u64,
}
struct Mesh {
    buffer: wgpu::Buffer,
    count: u32,
    ranges: Vec<Range<u32>>,
    atlas: Arc<Atlas>,
    hidden: Vec<u32>,
}
pub struct Page {
    ticket: Ticket,
    source: Weak<Prepared>,
    traffic_art: Arc<Atlas>,
    meshes: [Option<Mesh>; 2],
}
#[derive(Clone)]
struct Actor {
    source: Weak<Post>,
    buffer: wgpu::Buffer,
    count: u32,
    atlas: Arc<Atlas>,
}
pub struct Ready {
    owner: Arc<()>,
    atmosphere: Arc<()>,
    samples: u32,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    models: wgpu::Buffer,
    model_bind: wgpu::BindGroup,
    material: wgpu::Buffer,
    pipelines: [crate::sun_shadows::Pipeline; 2],
    pages: Vec<Page>,
    actors: Vec<Actor>,
    hidden_parts: bool,
    traffic: Option<Arc<Atlas>>,
    visible: bool,
    pending: Vec<Arc<Atlas>>,
}
const _: () = assert!(
    2 * size_of::<Ready>()
        + PAGES
            * (size_of::<Page>() + 2 * size_of::<Mesh>() + 3 * size_of::<Atlas>() + 2 * ACTORS * 4)
        + ACTORS * (size_of::<Actor>() + 2 * size_of::<usize>())
        <= CPU_BYTES
);
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub pages: usize,
    pub actors: usize,
    pub visible: bool,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
}
pub struct ActorFrame<'a> {
    ready: &'a mut Ready,
    actors: Vec<Actor>,
}
impl ActorFrame<'_> {
    pub fn publish(self) {
        self.ready.actors = self.actors;
        self.ready.pending.clear();
    }
}
pub fn shader() -> Result<String> {
    let full = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let prefix = &full[..full
        .find("struct Camera")
        .context("sign actual lighting prefix")?];
    let stop = include_str!("../../../shaders/stop_signs.wgsl");
    let ggx = &stop[stop.find("fn ggx_brdf").context("sign GGX")?
        ..stop.find("fn stop_lambert").context("sign GGX end")?];
    let standard=crate::stop_signs::shader::standard_body().replace("let rough=material.control.x;","let dx=abs(dpdx(n));let dy=abs(dpdy(n));let d=max(dx,dy);let rough=min(1.,material.control.x+max(d.x,max(d.y,d.z)));").replace("light.radiance.xyz*source_cloud(w)","light.radiance.xyz*source_cloud(w)*source_sun_visibility(w,n)");
    Ok(format!(
        "{prefix}\n{}",
        include_str!("../../../shaders/road_signs.wgsl")
            .replace("SIGN_MODEL_SLOTS", &MODEL_SLOTS.to_string())
            .replace("GGX_BODY", ggx)
            .replace("STANDARD_BODY", &standard)
    ))
}
#[test]
fn last_detached_sign_fits_shader_and_upload() {
    use wgpu::naga::{TypeInner, front::wgsl};
    let mut models = standing_models();
    models[ACTORS][3][0] = 7.;
    assert_eq!(models[0][3][0], 0.);
    assert_eq!(models.last().unwrap()[3][0], 7.);
    assert_eq!(size_of_val(&models), MODEL_UPLOAD_BYTES);
    assert!(size_of_val(&models) <= 16 * 1024);
    let code = shader().unwrap();
    let module = wgsl::parse_str(&code).unwrap();
    let (_, uniform) = module.global_variables.iter()
        .find(|(_, var)| var.name.as_deref() == Some("models")).unwrap();
    let TypeInner::Struct { span, .. } = module.types[uniform.ty].inner else {
        panic!("missing sign transform uniform")
    };
    assert_eq!(span as usize, MODEL_UPLOAD_BYTES);
}
impl Ready {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        let shared = r
            .shared_atmosphere
            .as_ref()
            .context("sign actual atmosphere")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.atmosphere, &shared.token)
                && r.source_scene
                    .as_ref()
                    .is_some_and(|s| s.sample_count() == self.samples),
            "sign same renderer/device/sample owner"
        );
        r.device_loss.check_owner(&self.owner)
    }
    fn atlases(&self) -> impl Iterator<Item = &Arc<Atlas>> {
        self.traffic
            .iter()
            .chain(self.pages.iter().map(|p| &p.traffic_art))
            .chain(
                self.pages
                    .iter()
                    .flat_map(|p| p.meshes.iter().flatten())
                    .map(|m| &m.atlas),
            )
            .chain(self.actors.iter().map(|a| &a.atlas))
            .chain(self.pending.iter())
    }
    pub fn gpu_bytes(&self) -> u64 {
        MODELS_BYTES
            + 16
            + self
                .pages
                .iter()
                .flat_map(|p| p.meshes.iter().flatten())
                .map(|m| m.buffer.size())
                .sum::<u64>()
            + self.actors.iter().map(|a| a.buffer.size()).sum::<u64>()
            + self
                .atlases()
                .enumerate()
                .filter(|(i, a)| !self.atlases().take(*i).any(|b| Arc::ptr_eq(a, b)))
                .map(|(_, a)| a.bytes)
                .sum::<u64>()
    }
    fn atlas(&self, source: [u8; 32], ids: &[u32]) -> Option<Arc<Atlas>> {
        self.traffic
            .iter()
            .chain(self.pending.iter())
            .chain(
                self.pages
                    .iter()
                    .flat_map(|p| p.meshes.iter().flatten())
                    .map(|m| &m.atlas),
            )
            .chain(self.actors.iter().map(|a| &a.atlas))
            .find(|a| a.source == source && a.ids == ids)
            .cloned()
    }
    pub fn current(&self, ticket: Ticket, source: &Arc<Prepared>) -> bool {
        self.pages
            .iter()
            .any(|p| p.ticket == ticket && std::ptr::eq(p.source.as_ptr(), Arc::as_ptr(source)))
    }
    pub fn actor_current(&self, posts: &[Arc<Post>]) -> bool {
        self.actors.len() == posts.len()
            && self
                .actors
                .iter()
                .zip(posts)
                .all(|(a, p)| a.source.ptr_eq(&Arc::downgrade(p)))
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        atmosphere: &'a wgpu::BindGroup,
        samples: u32,
        depth: bool,
        stats: &mut DrawStats,
    ) {
        if !self.visible {
            return;
        }
        let p = &self.pipelines[usize::from(samples == 1 && self.samples != 1)];
        pass.set_pipeline(if depth { p.depth_ref() } else { p });
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(2, &self.model_bind, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        for page in &self.pages {
            for mesh in page.meshes.iter().flatten() {
                pass.set_bind_group(1, &mesh.atlas.bind, &[]);
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                let mut start = 0;
                for part in &mesh.hidden {
                    let r = &mesh.ranges[*part as usize];
                    if start < r.start {
                        pass.draw(start..r.start, 0..1);
                        stats.road_sign_draws += 1;
                        stats.road_sign_triangles += u64::from((r.start - start) / 3);
                        stats.triangles += u64::from((r.start - start) / 3);
                    }
                    start = r.end;
                }
                if start < mesh.count {
                    pass.draw(start..mesh.count, 0..1);
                    stats.road_sign_draws += 1;
                    stats.road_sign_triangles += u64::from((mesh.count - start) / 3);
                    stats.triangles += u64::from((mesh.count - start) / 3);
                }
            }
        }
        for (i, a) in self.actors.iter().enumerate() {
            if a.count == 0 {
                continue;
            }
            pass.set_bind_group(1, &a.atlas.bind, &[]);
            pass.set_vertex_buffer(0, a.buffer.slice(..));
            pass.draw(0..a.count, (i as u32 + 1)..(i as u32 + 2));
            stats.road_sign_draws += 1;
            stats.road_sign_triangles += u64::from(a.count / 3);
            stats.triangles += u64::from(a.count / 3);
        }
    }
}
impl Renderer {
    async fn checked_sign_upload<T>(
        &self,
        label: &str,
        build: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        self.checked_sign_candidate(label, false, build).await
    }

    async fn checked_sign_candidate<T>(
        &self,
        label: &str,
        mapped_overlap: bool,
        build: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        self.poll_device_loss()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = build();
        let validation = validation.pop();
        let oom = oom.pop();
        let polled = if mapped_overlap {
            // The owner prepays mapped vertices plus any new atlas copies,
            // submits them ahead of the next draw and holds both generations
            // through ACK, even on a validation error.
            self.poll_device_loss()
        } else {
            let submission = self.queue.submit([]);
            crate::gpu_ready::wait(
                &self.device,
                &self.queue,
                submission,
                &self.device_loss,
                &self.lighting_owner,
                Duration::from_secs(10),
                label,
            ).await
        };
        let validation = validation.await;
        let oom = oom.await;
        polled?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "{label}: {validation:?} {oom:?}"
        );
        result
    }

    pub async fn prepare_road_signs(&mut self) -> Result<()> {
        if let Some(r) = &self.road_signs {
            return r.check(self);
        }
        let scene = self
            .source_scene
            .as_ref()
            .context("sign actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "sign actual atmosphere profile"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("sign atmosphere owner")?;
        let samples = scene.sample_count();
        let ready=self.checked_sign_upload("Source sign pipeline acknowledgement",||->Result<Ready>{
        let code = shader()?;
        ensure!(code.len() <= 1024 * 1024, "sign shader cold bound");
        let module = crate::portable_depth::create_with_quality(
            &self.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Source signs Standard/same rigid sun caster"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source sign art/Standard"),
                entries: &[
                    texture(0),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(16),
                        },
                        count: None,
                    },
                    texture(3),
                ],
            });
        let model_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source sign standing and rigid transforms"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(MODELS_BYTES),
                    },
                    count: None,
                }],
            });
        let models = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source sign standing and same rigid transforms"),
                contents: bytemuck::cast_slice(&standing_models()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let model_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source sign shared transforms"),
            layout: &model_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: models.as_entire_binding(),
            }],
        });
        let material = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source sign roughness/metalness"),
                contents: bytemuck::cast_slice(&[0.5f32, 0.15, 0., 0.]),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source Canvas clamp linear mip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(if self
                .adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING)
            {
                8
            } else {
                1
            }),
            ..Default::default()
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source sign real pass camera"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&model_layout),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let attributes =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        let pipeline = |count| {
            crate::sun_shadows::Pipeline::with_reflection(
                &self.device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Source standing signs and same rigid shadows"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_sign"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attributes,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_sign"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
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
                        count,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        let ready = Ready {
            owner: self.lighting_owner.clone(),
            atmosphere: shared.token.clone(),
            samples,
            layout,
            sampler,
            models,
            model_bind,
            material,
            pipelines: pipeline(samples),
            pages: Vec::with_capacity(PAGES),
            actors: Vec::with_capacity(ACTORS),
            hidden_parts: false,
            traffic: None,
            visible: false,
            pending: Vec::with_capacity(ACTORS),
        };
        Ok(ready)}).await?;
        self.road_signs = Some(ready);
        Ok(())
    }

    pub fn road_sign_art_current(&self, source: [u8; 32], ids: &[u32]) -> bool {
        self.road_signs
            .as_ref()
            .is_some_and(|r| r.atlas(source, ids).is_some())
    }
    pub async fn prepare_retained_sign_art(
        &mut self,
        source: [u8; 32],
        ids: &[u32],
        base: &Image,
        emissive: Option<&Image>,
    ) -> Result<()> {
        let a = self
            .checked_sign_upload("retained Source sign art acknowledgement", || {
                self.sign_atlas(source, ids, base, emissive)
            })
            .await?;
        let r = self.road_signs.as_mut().unwrap();
        if !r.pending.iter().any(|b| Arc::ptr_eq(b, &a)) {
            r.pending.push(a);
        }
        Ok(())
    }
    pub fn hide_road_signs(&mut self) {
        if let Some(r) = &mut self.road_signs {
            r.visible = false;
        }
    }
    pub fn road_signs_gpu_bytes(&self) -> u64 {
        self.road_signs.as_ref().map_or(0, Ready::gpu_bytes)
    }
    pub fn road_signs_current(&self, t: Ticket, p: &Arc<Prepared>) -> bool {
        self.road_signs
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && r.current(t, p))
    }
    pub fn road_signs_actors_current(&self, p: &[Arc<Post>]) -> bool {
        self.road_signs
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && r.actor_current(p))
    }
    /// One configured pool replacement, bounded by genuine authenticated Source
    /// parts already observed by the caller and the actual retained cohort.
    pub fn road_sign_actor_replacement_bytes(&self, posts: &[Arc<Post>], capacity: usize, source_vertices: usize) -> Result<usize> {
        ensure!(posts.len() <= capacity && capacity <= ACTORS, "sign selected rigid draw count");
        let largest=posts.iter().map(|p|p.vertices().len()).max().unwrap_or(0).max(source_vertices);
        if largest==0 { return Ok(0); }
        actor_upload::pool_bytes(largest,size_of::<Vertex>(),wgpu::COPY_BUFFER_ALIGNMENT,self.device.limits().max_buffer_size,capacity).context("sign actor replacement bound/overflow")
    }
    /// Current actors already own their GPU charge. Only genuinely new mapped
    /// buffers escape this candidate; no Queue staging buffer is created.
    pub fn road_sign_actor_upload_bytes(&self,posts:&[Arc<Post>])->Result<usize>{
        ensure!(posts.len()<=ACTORS,"sign selected rigid draw count");
        let r=self.road_signs.as_ref().context("sign renderer absent")?;r.check(self)?;
        let mut bytes=0usize;
        for post in posts {
            let ids=if post.mesh()==0{&[][..]}else{post.direction_ids()};
            let atlas=r.atlas(post.key().source,ids).context("retained sign original art recipe absent")?;
            let size=actor_upload::bytes(post.vertices().len(),size_of::<Vertex>(),wgpu::COPY_BUFFER_ALIGNMENT,self.device.limits().max_buffer_size).context("sign actor mapped buffer bound")?;
            let reused=r.actors.iter().any(|a|actor_upload::same(&a.source,post,&a.atlas,&atlas)&&a.buffer.size()==size);
            if !reused{bytes=bytes.checked_add(usize::try_from(size)?).context("sign actor candidate overflow")?;}
        }
        Ok(bytes)
    }
    pub fn road_signs_allocated(&self) -> bool {
        self.road_signs.is_some()
    }

    /// Count shared atlas ownership only when a page actually leaves.
    /// The caller fences exactly the decrease, even if an actor or a
    /// second page still owns some of the departing textures.
    pub fn retire_road_sign_pages(&mut self, wanted: &[Ticket]) -> Option<u64> {
        let r = self.road_signs.as_mut()?;
        if r.pages.iter().all(|p| wanted.contains(&p.ticket)) {
            return None;
        }
        let before = r.gpu_bytes();
        r.pages.retain(|p| wanted.contains(&p.ticket));
        let current = r.gpu_bytes();
        (current < before).then_some(current)
    }
    pub fn road_signs_status(&self) -> Option<Status> {
        self.road_signs.as_ref().map(|r| Status {
            ready: r.check(self).is_ok(),
            pages: r.pages.len(),
            actors: r.actors.len(),
            visible: r.visible,
            gpu_bytes: r.gpu_bytes(),
            cpu_bytes: CPU_BYTES,
        })
    }
    #[cfg_attr(
        target_arch = "wasm32",
        allow(
            clippy::arc_with_non_send_sync,
            reason = "Shared native/browser atlas ownership; browser GPU handles stay on its thread"
        )
    )]
    fn sign_atlas(
        &self,
        source: [u8; 32],
        ids: &[u32],
        base: &Image,
        emissive: Option<&Image>,
    ) -> Result<Arc<Atlas>> {
        let r = self
            .road_signs
            .as_ref()
            .context("sign renderer coordinator absent")?;
        if let Some(a) = r.atlas(source, ids) {
            return Ok(a);
        }
        ensure!(
            base.width <= self.device.limits().max_texture_dimension_2d
                && base.height <= self.device.limits().max_texture_dimension_2d,
            "sign actual atlas/device extent"
        );
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(format),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let image = |data: &[u8], w, h| {
            crate::native_asphalt::image::prepare_image(
                self,
                data,
                w,
                h,
                format,
                4,
            )
        };
        let b = image(&base.rgba, base.width, base.height);
        let e = if let Some(e) = emissive {
            ensure!(
                e.width == base.width && e.height == base.height,
                "Source sign atlas pair extent"
            );
            image(&e.rgba, e.width, e.height)
        } else {
            image(&[0, 0, 0, 255], 1, 1)
        };
        let bv = b.create_view(&Default::default());
        let ev = e.create_view(&Default::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source sign genuine Canvas art"),
            layout: &r.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&bv),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&r.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: r.material.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&ev),
                },
            ],
        });
        Ok(Arc::new(Atlas {
            source,
            ids: ids.to_vec(),
            _base: b,
            _emissive: e,
            bind,
            bytes: base.gpu_bytes() + emissive.map_or(4, Image::gpu_bytes),
        }))
    }
    pub async fn prepare_road_sign_page(
        &self,
        ticket: Ticket,
        source: &Arc<Prepared>,
        base: Option<&Image>,
        emissive: Option<&Image>,
        direction: Option<&Image>,
        mapped: Option<&sop_world::streaming::TemporaryGpu>,
    ) -> Result<Page> {
        let r = self.road_signs.as_ref().context("sign renderer absent")?;
        r.check(self)?;
        ensure!(
            ticket.tile == source.tile
                && source.owns_world(&source.world().context("sign current page World")?),
            "sign actual current tile owner"
        );
        if let Some(loan) = mapped {
            let mut bytes = [source.traffic(), source.directions()].into_iter().flatten()
                .try_fold(0usize, |n, mesh| n.checked_add(mesh.position().len().checked_mul(size_of::<Vertex>())?))
                .context("sign mapped geometry overflow")?;
            if r.atlas(source.source_digest, &[]).is_none() {
                let atlas = atlas_copy_bytes(base.context("sign base art not ready")?, emissive)?;
                bytes = bytes.checked_add(atlas).context("sign traffic copy overflow")?;
            }
            if !source.direction_ids().is_empty() && r.atlas(source.source_digest, source.direction_ids()).is_none() {
                let atlas = atlas_copy_bytes(direction.context("sign direction art not ready")?, None)?;
                bytes = bytes.checked_add(atlas).context("sign direction copy overflow")?;
            }
            ensure!(loan.bytes() >= bytes, "sign page copy credit");
        }
        self.checked_sign_candidate(
            "Source sign tile GPU acknowledgement", mapped.is_some(),
            || -> Result<Page> {
                let atlas = if let Some(a) = r.atlas(source.source_digest, &[]) {
                    a
                } else {
                    self.sign_atlas(
                        source.source_digest,
                        &[],
                        base.context("sign base art not ready")?,
                        emissive,
                    )?
                };
                let dir = if source.direction_ids().is_empty() {
                    None
                } else if let Some(a) = r.atlas(source.source_digest, source.direction_ids()) {
                    Some(a)
                } else {
                    Some(self.sign_atlas(
                        source.source_digest,
                        source.direction_ids(),
                        direction.context("sign original direction art not ready")?,
                        None,
                    )?)
                };
                let mut meshes = [None, None];
                for (i, arrays) in [source.traffic(), source.directions()]
                    .into_iter()
                    .enumerate()
                {
                    if let Some(a) = arrays
                        && !a.position().is_empty()
                    {
                        let mut vertices = Vec::new();
                        vertices.try_reserve_exact(a.position().len())?;
                        for k in 0..a.position().len() {
                            vertices.push(Vertex {
                                position: a.position()[k],
                                normal: a.normal()[k],
                                color: a.color()[k],
                                uv: a.uv()[k],
                            });
                        }
                        let buffer = crate::buffer_upload::create(
                            &self.device,
                            "Source sign complete tile mesh",
                            bytemuck::cast_slice(&vertices),
                            wgpu::BufferUsages::VERTEX,
                        )?;
                        let mut ranges = Vec::new();
                        ranges.try_reserve_exact(a.ranges().len())?;
                        for k in 0..a.ranges().len() {
                            let [s, n] = a.range(k).context("sign original part range")?;
                            ranges.push(u32::try_from(s)?..u32::try_from(s + n)?);
                        }
                        meshes[i] = Some(Mesh {
                            buffer,
                            count: u32::try_from(vertices.len())?,
                            ranges,
                            atlas: if i == 0 {
                                atlas.clone()
                            } else {
                                dir.clone().context("direction original atlas absent")?
                            },
                            hidden: Vec::with_capacity(ACTORS),
                        });
                    }
                }
                Ok(Page {
                    ticket,
                    source: Arc::downgrade(source),
                    traffic_art: atlas,
                    meshes,
                })
            },
        )
        .await
    }

    pub fn install_road_sign_page(&mut self, page: Page) -> Result<()> {
        let r = self.road_signs.as_mut().context("sign renderer absent")?;
        if r.traffic.is_none() {
            r.traffic = Some(page.traffic_art.clone());
        }
        if let Some(old) = r
            .pages
            .iter_mut()
            .find(|p| p.ticket.tile == page.ticket.tile)
        {
            *old = page;
        } else {
            ensure!(r.pages.len() < PAGES, "sign actual page capacity");
            r.pages.push(page);
        }
        Ok(())
    }
    pub async fn prepare_road_sign_actors(
        &mut self,
        posts: &[Arc<Post>],
    ) -> Result<ActorFrame<'_>> {
        self.prepare_road_sign_actor_frame(posts, None).await
    }
    /// When provided, the mapped copy credit and all retired resources must
    /// follow the next submission even on failed publication.
    pub async fn prepare_road_sign_actor_frame(
        &mut self,
        posts: &[Arc<Post>],
        mapped: Option<&sop_world::streaming::TemporaryGpu>,
    ) -> Result<ActorFrame<'_>> {
        ensure!(posts.len() <= ACTORS, "sign selected rigid draw count");
        let r = self.road_signs.as_ref().context("sign renderer absent")?;
        r.check(self)?;
        let quoted=self.road_sign_actor_upload_bytes(posts)?;
        ensure!(mapped.is_none_or(|loan| loan.bytes() >= quoted), "sign actor copy credit");
        let actors = self
            .checked_sign_candidate(
                "Source sign selected body GPU acknowledgement", mapped.is_some(),
                || -> Result<Vec<Actor>> {
                    let mut actors = Vec::new();
                    actors.try_reserve_exact(ACTORS)?;
                    let mut allocated=0usize;
                    for post in posts {
                        let ids = if post.mesh() == 0 {
                            &[][..]
                        } else {
                            post.direction_ids()
                        };
                        let atlas = r
                            .atlas(post.key().source, ids)
                            .context("retained sign original art recipe absent")?;
                        let bytes=actor_upload::bytes(post.vertices().len(),size_of::<Vertex>(),wgpu::COPY_BUFFER_ALIGNMENT,self.device.limits().max_buffer_size).context("sign actual mapped buffer bound")?;
                        if let Some(old)=r.actors.iter().find(|a|actor_upload::same(&a.source,post,&a.atlas,&atlas)&&a.buffer.size()==bytes){actors.push(old.clone());continue;}
                        let buffer = crate::buffer_upload::create(
                            &self.device,
                            "Source sign same selected rigid mesh",
                            bytemuck::cast_slice(post.vertices()),
                            wgpu::BufferUsages::VERTEX,
                        )?;
                        ensure!(buffer.size()==bytes,"sign actual mapped buffer differs from quote");
                        allocated=allocated.checked_add(usize::try_from(bytes)?).context("sign actual actor allocation overflow")?;
                        actors.push(Actor {
                            source: Arc::downgrade(post),
                            buffer,
                            count: u32::try_from(post.vertices().len())?,
                            atlas,
                        });
                    }
                    ensure!(allocated==quoted,"sign actor candidate changed after exact quote");
                    Ok(actors)
                },
            )
            .await?;
        Ok(ActorFrame {
            ready: self.road_signs.as_mut().unwrap(),
            actors,
        })
    }
    pub fn update_road_sign_poses(&mut self, street: bool, posts: &[PostPose]) -> Result<()> {
        let r = self.road_signs.as_mut().context("sign renderer absent")?;
        ensure!(
            r.actors.len() == posts.len(),
            "sign same selected body draw roster"
        );
        let mut detached = false;
        for (actor, (post, down, _)) in r.actors.iter_mut().zip(posts) {
            ensure!(
                actor.source.as_ptr() == Arc::as_ptr(post),
                "sign same actor draw key"
            );
            if *down {
                detached = true;
            } else {
                actor.count = 0;
            }
        }
        // Pages start with no hidden ranges. A removed actor can still have
        // hidden a part, so clear the previous masks even on a new roster.
        let was_detached = r.hidden_parts;
        if was_detached {
            for p in &mut r.pages {
                for m in p.meshes.iter_mut().flatten() {
                    m.hidden.clear();
                }
            }
        }
        r.hidden_parts = detached;
        if !detached && !was_detached {
            // A new device starts with identities. Restore all slots once
            // after the last detached actor, including on roster replacement.
            r.visible = street;
            return Ok(());
        }
        let mut matrices = standing_models();
        for (i, (post, down, matrix)) in posts.iter().enumerate() {
            if !down {
                continue;
            }
            r.actors[i].count = u32::try_from(post.vertices().len())?;
            matrices[i + 1] = *matrix;
            for page in &mut r.pages {
                if page.ticket.tile == post.key().ticket.tile
                    && let Some(m) = &mut page.meshes[post.mesh() as usize]
                {
                    m.hidden.push(post.part());
                }
            }
        }
        for page in &mut r.pages {
            for m in page.meshes.iter_mut().flatten() {
                m.hidden.sort_unstable();
                m.hidden.dedup();
                ensure!(
                    m.hidden.iter().all(|i| (*i as usize) < m.ranges.len()),
                    "sign same standing part ownership"
                );
            }
        }
        self.queue
            .write_buffer(&r.models, 0, bytemuck::cast_slice(&matrices));
        r.visible = street;
        Ok(())
    }
}
