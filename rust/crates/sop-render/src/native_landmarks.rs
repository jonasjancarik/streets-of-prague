//! Authored static landmark atlases. World-space source vertices, original UVs
//! and normals share the established camera, cutaway, Lambert light and fog.
crate::antialiasing::visit::fields!(Ready; pipeline, double_pipeline, glass, double_glass; owner,samples=>{owner.samples=samples;});
pub(crate) mod filtering;
use anyhow::{Context, Result, ensure};
use sop_world::{bounded::World, landmarks::Replacement, streaming::Ticket};
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
pub mod shader;
mod upload;
#[cfg(not(target_arch="wasm32"))]
mod reuse;
#[derive(serde::Serialize)]
pub struct LandmarkPagesStatus {
    ready: bool,
    pages: Vec<LandmarkPageStatus>,
}
#[derive(serde::Serialize)]
pub struct LandmarkPageStatus {
    model_cpu_bytes: usize,
    ticket: Ticket,
    ready: bool,
    models: Vec<LandmarkModelStatus>,
}
#[derive(serde::Serialize)]
pub struct LandmarkModelStatus {
    name: Option<String>,
    current_owner: bool,
    indices: u32,
    bytes: u64,
    upload: Option<LandmarkUploadStatus>,
}
#[derive(serde::Serialize)]
pub struct LandmarkUploadStatus {
    phase: &'static str,
    completed: usize,
    total: usize,
    debited: usize,
    image: usize,
}

pub const PAGE_ALLOWANCE: usize = sop_world::landmarks::PAGE_ALLOWANCE;
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipeline: crate::antialiasing::Pipeline,
    glass: crate::antialiasing::Pipeline,
    double_glass: crate::antialiasing::Pipeline,
    double_pipeline: crate::antialiasing::Pipeline,
    layout: wgpu::BindGroupLayout,
    cut: wgpu::Buffer,
    sampler: wgpu::Sampler,
    detail: wgpu::TextureView,
}
pub(crate) struct GpuModel {
    upload: Option<Box<upload::Upload>>,
    pub ticket: Ticket,
    source: Weak<Replacement>,
    world: Weak<World>,
    minute: std::sync::atomic::AtomicU32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    images: Vec<GpuImage>,
    bounds: [[f32; 3]; 2],
    texture_bytes: u64,
    // Last field: all aliased resource handles drop before its last receipt.
    #[cfg(not(target_arch="wasm32"))]
    shared:Option<Arc<reuse::Owner>>,
}
pub(crate) struct GpuImage {
    texture: wgpu::Texture,
    style: wgpu::Buffer,
    bind: wgpu::BindGroup,
}
impl GpuModel {
    pub(crate) fn update_dial(&self,queue:&wgpu::Queue,minute:u32,stats:&mut crate::diagnostics::DrawStats){
        use std::sync::atomic::Ordering;
        if self.minute.load(Ordering::Relaxed)==minute{return;}
        if let Some(source)=self.source.upgrade() && let Some(dial)=&source.model.dial {
            let (start,vertices)=dial.vertices(&source.model,minute);
            let bytes=bytemuck::cast_slice(&vertices);
            queue.write_buffer(&self.vertices,(start*40) as u64,bytes);
            stats.upload_bytes+=bytes.len() as u64;
            stats.upload_calls+=1;
        }
        self.minute.store(minute,Ordering::Relaxed);
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,kit:&'a crate::sun_shadows::Static,matrix:[[f32;4];4],view:(bool,bool),stats:&mut crate::diagnostics::DrawStats){
 if !self.visible(matrix){return;}let Some(source)=self.source.upgrade()else{return;};pass.set_vertex_buffer(0,self.vertices.slice(..));pass.set_index_buffer(self.indices.slice(..),wgpu::IndexFormat::Uint32);for part in &source.model.primitives{if part.opacity()<100{continue;}let Some(double)=part.visible_side(view.0,view.1)else{continue;};pass.set_pipeline(kit.landmark(double));pass.draw_indexed(part.first_triangle*3..(part.first_triangle+part.triangles)*3,0,0..1);stats.sun_shadow_landmark_draws+=1;stats.sun_shadow_triangles+=u64::from(part.triangles);}
 }
 pub(crate) fn bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes
    }
    pub(crate) fn buffer_bytes(&self) -> u64 {
        self.vertices.size()
            + self.indices.size()
            + self.images.iter().map(|t| t.style.size()).sum::<u64>()
            + self.upload.as_ref().map_or(0, |p| p.uniform_bytes())
    }
    pub(crate) fn texture_bytes(&self) -> u64 {
        self.texture_bytes
    }
    pub(crate) fn check(&self) -> Result<()> {
        ensure!(
            self.upload.is_none(),
            "landmark private upload is incomplete"
        );
        self.check_source()
    }
    fn check_source(&self) -> Result<()> {
        let world = self
            .world
            .upgrade()
            .context("landmark page source World retired")?;
        let source = self
            .source
            .upgrade()
            .context("landmark page source replacement retired")?;
        ensure!(
            source.tile == self.ticket.tile
                && source.model.owns(&world.index)
                && world
                    .landmarks
                    .replacements
                    .iter()
                    .any(|p| Arc::ptr_eq(p, &source)),
            "landmark page actual map/ticket ownership"
        );
        Ok(())
    }
    pub(crate) fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        self.upload.is_none()
            && sop_world::chunks::Chunk {
                vertices: Vec::new(),
                indices: Vec::new(),
                bounds: self.bounds,
                double_sided: false,
                visibility: Default::default(),
                material: Default::default(),
                role: Default::default(),
            }
            .visible(matrix)
    }
}
impl Ready {
    pub(crate) fn check(&self, r: &crate::Renderer) -> Result<()> {
        let atmosphere = r
            .shared_atmosphere
            .as_ref()
            .context("landmark actual atmosphere")?;
        let scene = r
            .source_scene
            .as_ref()
            .context("landmark actual HDR scene")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.shared, &atmosphere.token)
                && self.samples == scene.sample_count(),
            "landmark renderer/atmosphere/sample owner"
        );
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn upload_frame(
        &self,
        queue: &wgpu::Queue,
        frame: &crate::native_windows::NativeWindowFrame,
    ) {
        queue.write_buffer(&self.cut, 0, &frame.uniform_bytes()[..16]);
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        models: impl Iterator<Item = &'a GpuModel> + Clone,
        main:crate::source_scene::MainView<'_>,
        (street,inside,front):(bool,bool,bool),
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        for transparent in [false,true] {
        if front && transparent {continue;}
        for model in models.clone() {
            if !model.visible(*main.matrix) {
                if transparent || front {continue;} stats.landmark_culled += 1;
                continue;
            }
            let Some(source) = model.source.upgrade() else {
                continue;
            };
            if front && !source.model.primitives.iter().any(|p|p.portal_front()){continue;}
            if main.hidden(model.bounds) {
                if transparent || front {continue;} stats.landmark_culled += 1;
                stats.omitted_street_part(source.model.primitives.iter().map(|p|u64::from(p.triangles)).sum());
                continue;
            }
            pass.set_vertex_buffer(0, model.vertices.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
            for part in &source.model.primitives {
                if (part.opacity()<100)!=transparent || part.portal_front()!=front {continue;}
                let Some(double)=part.visible_side(street,inside) else{continue;};
                let first = 100-part.opacity() + 128*u32::from(double);
                pass.set_pipeline(match (transparent,double) {
                    (false,false)=> &self.pipeline, (false,true)=> &self.double_pipeline,
                    (true,false)=> &self.glass, (true,true)=> &self.double_glass,
                });
                pass.set_bind_group(1, &model.images[part.texture as usize].bind, &[]);
                pass.draw_indexed(
                    part.first_triangle * 3..(part.first_triangle + part.triangles) * 3,
                    0,
                    first..first+1,
                );
                stats.zizkov_near |= source.model.name.as_ref()=="zizkov";
                stats.landmark_draws += 1;
                stats.landmark_triangles += u64::from(part.triangles);
                stats.triangles += u64::from(part.triangles);
            }
            }
        }
    }
}
impl crate::Renderer {
    pub async fn prepare_native_landmarks(&mut self, samples: u32) -> Result<()> {
        let ready=self.compile_landmarks(samples)?.await?;
        self.install_landmarks(ready)
    }

    pub(crate) fn compile_landmarks(&self,samples:u32)
        ->Result<impl Future<Output=Result<Ready>> + '_> {
        ensure!(self.device.limits().max_uniform_buffers_per_shader_stage>=8,"landmark shared roof flag uniform limit");
        crate::source_shaders::require_world_extension(&self.device)?;
        self.next_source_generation()?;
        ensure!(
            self.native_landmarks.is_none() && [1, 2, 4, 8].contains(&samples),
            "landmark pipeline initial preparation"
        );
        ensure!(
            self.native_windows_ready(),
            "landmark actual Source cutaway consumer unavailable; retain original IPR"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("landmark shared atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("landmark actual light")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        ensure!(
            self.device.limits().max_texture_dimension_2d >= 1024,
            "landmark texture device dimension"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        use wgpu::util::DeviceExt;
        ensure!(self.device.limits().max_inter_stage_shader_variables>=8,"landmark finish varyings");
        let code = shader::shader()?;
        let pixels=finish_pixels()?;
        self.poll_device_loss()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let detail=self.device.create_texture_with_data(&self.queue,&wgpu::TextureDescriptor{
            label:Some("Source landmark detail"),size:wgpu::Extent3d{width:512,height:512,depth_or_array_layers:1},
            mip_level_count:10,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
            usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]
        },wgpu::util::TextureDataOrder::LayerMajor,&pixels).create_view(&Default::default());
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("authored landmark atlas and shared cutaway"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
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
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(16),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry{binding:4,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:std::num::NonZeroU64::new(16)},count:None},
                ],
            });
        let cut = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("landmark same Source cutaway"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("authored glTF repeat trilinear anisotropy4"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let environment=self.car_environment()?;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("landmark same camera/light/fog"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&environment.layout),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("authored static landmark Lambert atlas"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Sint16x4];
        let make_pipeline = |cull_mode, transparent:bool| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("authored landmark opaque HDR"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 40,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_landmark"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: transparent.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!transparent),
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
        };
        use crate::antialiasing::street_variants;
        let ([pipeline, double_pipeline, glass, double_glass], workers) = street_variants::prepare(
            self, |slot| make_pipeline((slot % 2 == 0).then_some(wgpu::Face::Back),slot>=2), street_variants::pop,
        );
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        Ok(async move {
            let polled = self.device.poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            });
            let validation = validation.await;
            let oom = oom.await;
            polled?;
            for errors in workers { errors.await?; }
            self.poll_device_loss()?;
            ensure!(
                validation.is_none() && oom.is_none(),
                "landmark pipeline prepare {validation:?} {oom:?}"
            );
            Ok(Ready {
                owner: self.lighting_owner.clone(),
                shared: shared.token.clone(),
                samples,
                pipeline,
                double_pipeline,
                glass, double_glass,
                layout,
                cut,
                sampler,
                detail,
            })
        })
    }

    pub(crate) fn install_landmarks(&mut self,ready:Ready)->Result<()> {
        self.poll_device_loss()?;
        let generation=self.next_source_generation()?;
        self.native_landmarks=Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_landmarks_ready(&self) -> bool {
        self.native_landmarks.is_some()
    }
    pub fn landmark_pages_status(&self) -> LandmarkPagesStatus {
        LandmarkPagesStatus {
            ready: self.native_landmarks_ready(),
            pages: self
                .pages
                .iter()
                .filter(|(_, p)| !p.landmarks.is_empty())
                .map(|(&ticket, p)| LandmarkPageStatus {
                    model_cpu_bytes: std::mem::size_of_val(&p.landmarks)
                        + p.landmarks.capacity() * std::mem::size_of::<GpuModel>()
                        + p.landmarks
                            .iter()
                            .map(|m| {
                                m.images.capacity() * std::mem::size_of::<GpuImage>()
                                    + m.upload.as_ref().map_or(0, |u| u.cpu_bytes())
                            })
                            .sum::<usize>(),
                    ticket,
                    ready: p.ready,
                    models: p
                        .landmarks
                        .iter()
                        .map(|m| LandmarkModelStatus {
                            name: m.source.upgrade().map(|p| p.model.name.to_string()),
                            current_owner: m.check().is_ok(),
                            indices: m.count,
                            bytes: m.bytes(),
                            upload: m.upload.as_ref().map(|u| {
                                let (phase, completed, total, debited, image) = u.status();
                                LandmarkUploadStatus {
                                    phase,
                                    completed,
                                    total,
                                    debited,
                                    image,
                                }
                            }),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn landmark_uniform_bytes(&self) -> u64 {
        if self.native_landmarks.is_some() {
            16
        } else {
            0
        }
    }
    pub fn landmark_texture_bytes(&self) -> u64 {
        let detail=if self.native_landmarks.is_some(){DETAIL_BYTES as u64}else{0};
        #[cfg(not(target_arch="wasm32"))]
        {detail+self.pages.values().flat_map(|p|&p.landmarks).filter(|m|m.shared.is_none()).map(GpuModel::texture_bytes).sum::<u64>()+self.shared_landmark_bytes().1}
        #[cfg(target_arch="wasm32")]
        {detail+self.pages.values().flat_map(|p|&p.landmarks).map(GpuModel::texture_bytes).sum::<u64>()}
    }
    pub fn expect_tile_landmarks(&mut self, ticket: Ticket, world: &Arc<World>) -> Result<()> {
        let n = world.landmarks.replacements.len();
        ensure!(
            n <= sop_world::landmarks::MAX_REPLACEMENTS,
            "all landmark page offers exceed family bound"
        );
        if n != 0 {
            self.native_landmarks
                .as_ref()
                .context("landmark complete pipeline absent")?
                .check(self)?;
        }
        let page = self.pages.entry(ticket).or_insert(crate::pages::Page {
            #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
            landmarks: Vec::new(),
            landmark_expected: None,
            landmark_world: None,
            chimney:None,
            close: None,
            trams: Vec::new(),
            tram_masks: Vec::new(),
            tram_expected: None,
            tram_source: false,
            tram_identity: None,
            #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
            primary_heads: [0;4], chunks: Vec::new(),
            stone: Vec::new(),
            ready: false,render_enabled:None,
            water_chunks: None,
            land: Vec::new(),
            land_expected: None,
            land_source: false,
            fences: Vec::new(),
            fence_expected: None,
            fence_source: false,
            fence_identity: None,
        });
        let weak = Arc::downgrade(world);
        ensure!(
            !page.ready
                && page.landmark_expected.is_none_or(|old| old == n)
                && page
                    .landmark_world
                    .as_ref()
                    .is_none_or(|old| old.ptr_eq(&weak)),
            "landmark exact Source expectation changed"
        );
        ensure!(
            page.landmarks.len() <= n,
            "landmark page actual count exceeds expectation"
        );
        page.landmark_expected = Some(n);
        page.landmark_world = Some(weak);
        page.landmarks.try_reserve_exact(n - page.landmarks.len())?;
        ensure!(
            page.landmarks.capacity() * std::mem::size_of::<GpuModel>() <= n * PAGE_ALLOWANCE,
            "landmark actual page metadata capacity"
        );
        Ok(())
    }
    /// Every RGB/mip submission has synchronously acknowledged in advance().
    /// A complete upload has dropped its scratch/mip uniform. This proof is
    /// tied to THIS device, exact ticket, World and replacement ordinal.
    pub fn acknowledged_landmark_gpu_bytes(&self,ticket:Ticket,world:&Arc<World>)->Result<usize>{
        self.poll_device_loss()?;
        let page=self.pages.get(&ticket).context("landmark retained invoice page absent")?;
        ensure!(page.landmark_world.as_ref().is_some_and(|p|p.ptr_eq(&Arc::downgrade(world)))
            &&page.landmark_expected==Some(world.landmarks.replacements.len())
            &&page.landmarks.len()==world.landmarks.replacements.len(),"landmark retained invoice owner/count");
        let mut bytes=0usize;
        for (gpu,source) in page.landmarks.iter().zip(&world.landmarks.replacements){
            gpu.check()?;
            ensure!(gpu.ticket==ticket&&gpu.world.ptr_eq(&Arc::downgrade(world))
                &&gpu.source.ptr_eq(&Arc::downgrade(source)),"landmark retained invoice exact source");
            ensure!(gpu.bytes()==source.model.gpu_bytes() as u64,"landmark actual retained buffer/atlas invoice");
            bytes=bytes.checked_add(usize::try_from(gpu.bytes())?).context("landmark retained GPU sum")?;
        }
        Ok(bytes)
    }
    /// Resume one private model. Native advances its part only after true.
    pub fn upload_landmark_model_bounded(
        &mut self,
        ticket: Ticket,
        world: &Arc<World>,
        at: usize,
        left: &mut usize,
    ) -> Result<bool> {
        self.poll_device_loss()?;
        self.native_landmarks
            .as_ref()
            .context("landmark pipeline absent")?
            .check(self)?;
        let source = world
            .landmarks
            .replacements
            .get(at)
            .context("landmark actual upload ordinal")?;
        let page = self
            .pages
            .get(&ticket)
            .context("landmark expectation before upload")?;
        ensure!(
            !page.ready
                && (page.landmarks.len() == at || page.landmarks.len() == at + 1)
                && page
                    .landmark_world
                    .as_ref()
                    .is_some_and(|p| p.ptr_eq(&Arc::downgrade(world))),
            "landmark actual current upload owner/order"
        );
        if page.landmarks.len() == at {
            if *left < source.model.textures.len() * 16 + sop_world::models::landmarks::upload_budget::MIP_UNIFORM_BYTES {
                return Ok(false);
            }
            let model = self.begin_landmark_model(ticket, world, source)?;
            self.pages
                .get_mut(&ticket)
                .context("landmark page retired during allocation")?
                .landmarks
                .push(model);
        }
        let page = self
            .pages
            .get_mut(&ticket)
            .context("landmark page retired during upload")?;
        let metadata = std::mem::size_of_val(&page.landmarks)
            + page.landmarks.capacity() * std::mem::size_of::<GpuModel>()
            + page
                .landmarks
                .iter()
                .map(|m| {
                    m.images.capacity() * std::mem::size_of::<GpuImage>()
                        + m.upload.as_ref().map_or(0, |u| u.cpu_bytes())
                })
                .sum::<usize>();
        ensure!(
            metadata + 128 <= world.landmarks.replacements.len() * PAGE_ALLOWANCE,
            "landmark actual pending page CPU allowance"
        );
        let gpu = &mut page.landmarks[at];
        ensure!(
            gpu.ticket == ticket
                && gpu.source.ptr_eq(&Arc::downgrade(source))
                && gpu.world.ptr_eq(&Arc::downgrade(world)),
            "landmark exact resumed source"
        );
        gpu.check_source()?;
        let complete = upload::advance(&self.device, &self.queue, gpu, &source.model, left)?;
        self.poll_device_loss()?;
        Ok(complete)
    }
    fn begin_landmark_model(
        &self,
        ticket: Ticket,
        world: &Arc<World>,
        source: &Arc<Replacement>,
    ) -> Result<GpuModel> {
        let kit = self
            .native_landmarks
            .as_ref()
            .context("landmark pipeline absent")?;
        kit.check(self)?;
        let windows = self.native_windows.as_ref().context("landmark Source roof weather owner absent")?;
        let model = &source.model;
        ensure!(
            source.tile == ticket.tile && model.owns(&world.index) && model.atlases_ready(),
            "landmark actual map/ticket/atlas bank"
        );
        ensure!(
            model
                .textures
                .iter()
                .flat_map(|t| t.size)
                .all(|n| n <= self.device.limits().max_texture_dimension_2d),
            "landmark actual texture limits"
        );
        let vertex_bytes = model.vertices.len() * 40;
        let index_bytes = model.triangles.len() * 12;
        ensure!(
            vertex_bytes > 0
                && vertex_bytes as u64 <= self.device.limits().max_buffer_size
                && index_bytes > 0
                && index_bytes as u64 <= self.device.limits().max_buffer_size,
            "landmark actual buffer limits"
        );
        self.poll_device_loss()?;
        let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("private landmark vertices"),
            size: vertex_bytes as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        let indices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("private landmark indices"),
            size: index_bytes as u64,
            usage: wgpu::BufferUsages::INDEX,
            mapped_at_creation: true,
        });
        let mut images = Vec::new();
        images.try_reserve_exact(model.textures.len())?;
        for (at, image) in model.textures.iter().enumerate() {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("private Source landmark image"),
                size: wgpu::Extent3d {
                    width: image.size[0],
                    height: image.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 32 - image.size[0].max(image.size[1]).leading_zeros(),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: crate::building_plaster_mips::USAGES,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let style = crate::buffer_upload::create(
                &self.device,
                "static Source landmark material",
                bytemuck::cast_slice(&[
                    model.style as u32,
                    u32::from(model.texture_double_sided(at)),
                    0,
                    0,
                ]),
                wgpu::BufferUsages::UNIFORM,
            )?;
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("actual Source landmark image"),
                layout: &kit.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&kit.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: kit.cut.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: style.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: windows.roof_weather.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::TextureView(&kit.detail)},
                ],
            });
            images.push(GpuImage {
                texture,
                style,
                bind,
            });
        }
        let pending = upload::Upload::new(
            &self.device,
            model,
            images.capacity() * std::mem::size_of::<GpuImage>(),
        )?;
        self.poll_device_loss()?;
        Ok(GpuModel {
            upload: Some(Box::new(pending)),
            #[cfg(not(target_arch="wasm32"))]
            shared:None,
            ticket,
            source: Arc::downgrade(source),
            world: Arc::downgrade(world),
            minute: std::sync::atomic::AtomicU32::new(u32::MAX),
            vertices,
            indices,
            count: u32::try_from(model.triangles.len() * 3)?,
            images,
            bounds: model.bounds.map(|p| p.map(|v| v as f32)),
            texture_bytes: model.textures.iter().map(|t| t.mip_bytes() as u64).sum(),
        })
    }
}
const _: () = assert!(std::mem::size_of::<GpuModel>() <= PAGE_ALLOWANCE);

const DETAIL_BYTES:usize=4*(512*512*4-1)/3;
fn finish_pixels()->Result<Vec<u8>>{
    let mut image=image::load_from_memory_with_format(include_bytes!("../../../../public/landmark-detail.png"),image::ImageFormat::Png)?.into_rgba8();
    ensure!(image.dimensions()==(512,512),"landmark finish dimensions");
    // Match TextureLoader's flipped rows and linear mip generation.
    image::imageops::flip_vertical_in_place(&mut image);
    let mut pixels=Vec::new();
    pixels.try_reserve_exact(DETAIL_BYTES)?;
    pixels.extend_from_slice(image.as_raw());
    for i in 1..=9{
        let side=512>>i;
        image=image::RgbaImage::new(side,side);
        let start=pixels.len()-(side*side*16) as usize;
        let width=(side*8) as usize;
        for (y,row) in image.rows_mut().enumerate(){
            for (x,p) in row.enumerate(){
                for c in 0..4{
                    let a=start+2*y*width+x*8+c;
                    p[c]=(([a,a+4,a+width,a+4+width].map(|i|u16::from(pixels[i])).iter().sum::<u16>()+2)/4) as u8;
                }
            }
        }
        pixels.extend_from_slice(image.as_raw());
    }
    Ok(pixels)
}
