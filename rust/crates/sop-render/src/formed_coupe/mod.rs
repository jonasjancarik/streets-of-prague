//! Additive uninstalled actual Coupe family. Shares the checked near bank's
//! 144B poses/registration and never creates per-car resources or motion clocks.
crate::antialiasing::visit::fields!(ReadyFormedCoupe; pipelines; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    CameraUniform, Renderer,
    city_cars::near::ReadyNearCityCars,
    formed_sedan::Weather,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    formed_coupe::{GEOMETRY_BYTES, PreparedFormedCoupe},
};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
mod shader;
#[cfg(test)]
mod tests;
pub use shader::shader;
pub const OWNED_GPU_BYTES: u64 = GEOMETRY_BYTES as u64 + 16;
const COUPE: usize = 4;
#[derive(Clone, Copy)]
pub struct Frame {
    camera: CameraUniform,
    weather: [f32; 4],
}
impl Frame {
    pub fn new(camera: sop_core::Camera, aspect: f32, weather: Weather, wear: f32) -> Result<Self> {
        ensure!(
            wear.is_finite() && (0.0..=1.).contains(&wear),
            "formed Coupe source wear invalid"
        );
        // Same actual camera and Native weather admission as existing coachwork;
        // there is no invented time, view policy, occupied flag or speed input.
        let _ = crate::formed_sedan::Frame::new(camera, aspect, weather.wet(), weather.snow())?;
        Ok(Self {
            camera: CameraUniform::new(camera, aspect),
            weather: [weather.wet(), weather.snow(), wear, 0.],
        })
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct DrawCounts {
    pub draws: u64,
    pub instances: u64,
    pub triangles: u64,
}
pub struct ReadyFormedCoupe {
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    light: Arc<()>,
    near: Arc<()>,
    profile: SourceProfile,
    preparation:crate::formed_sedan::Profile,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    weather: wgpu::Buffer,
    material_bind: wgpu::BindGroup,
    pipelines: [crate::sun_shadows::Pipeline; 2],
    registration: wgpu::Texture,
    shared_registration_bytes: u64,
    frame: Option<Frame>,
    /// The car environment whose views the material group embeds.
    environment: Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) probe_sampling:Option<Arc<crate::car_probe::Sampling>>,
}
impl ReadyFormedCoupe {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.weather.size()}
    pub fn owns(&self, s: &PreparedFormedCoupe) -> bool {
        s.owns(&self.owner)
    }
    pub fn source_profile(&self) -> SourceProfile {
        self.profile
    }
    pub const fn profile(&self) -> crate::formed_sedan::Profile {
        self.preparation
    }
    pub fn instance_count(&self, near: &ReadyNearCityCars) -> Result<u32> {
        ensure!(
            Arc::ptr_eq(&self.near, near.token()),
            "formed Coupe foreign near cohort"
        );
        let range = &near.formed_pose_resources().2[COUPE];
        Ok(if self.frame.is_some() {
            range.end - range.start
        } else {
            0
        })
    }
    pub fn sample_count(&self) -> u32 {
        self.samples
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.weather.size()
    }
    pub const fn texture_bytes(&self) -> u64 {
        0
    }
    pub fn retained_gpu_bytes(&self) -> u64 {
        self.buffer_bytes()
    }
    pub const fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>()
    }
    /// Already charged to the existing Hatch atlas owner; never add a duplicate.
    pub fn shared_registration_bytes(&self) -> u64 {
        self.shared_registration_bytes
    }
    pub fn clear(&mut self) {
        self.frame = None;
    }
    pub fn check(&self, r: &Renderer, s: &PreparedFormedCoupe) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            self.owns(s)
                && Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation,
            "formed Coupe source/renderer/generation mismatch"
        );
        let scene = r
            .source_scene
            .as_ref()
            .context("formed Coupe source scene removed")?;
        r.check_source_owner(scene)?;
        let near = r
            .near_city_cars
            .as_ref()
            .context("formed Coupe near source removed")?;
        near.check(r)?;
        let light = r
            .shared_lighting
            .as_ref()
            .context("formed Coupe lighting removed")?;
        let hatch = r
            .hatch
            .as_ref()
            .context("formed Coupe registration source removed")?;
        ensure!(
            Arc::ptr_eq(&self.scene, scene.city_token())
                && self.profile == scene.profile()
                && self.samples == scene.sample_count()
                && Arc::ptr_eq(&self.near, near.token())
                && Arc::ptr_eq(&self.light, light.atmosphere_resources().3)
                && hatch.registration_resources().0 == &self.registration
                && Arc::ptr_eq(&r.car_environment()?.token, &self.environment),
            "formed Coupe shared owner/profile replaced"
        );
        Ok(())
    }
    /// Parent preflights this before publishing/writing any shared near cohort.
    pub fn prepare_frame(
        &self,
        r: &Renderer,
        s: &PreparedFormedCoupe,
        _frame: &Frame,
    ) -> Result<()> {
        self.check(r, s)
    }
    /// After all family preflights. No pose copies, allocation or registration
    /// updates; returns actual logical queue bytes (zero for unchanged weather).
    pub fn upload_frame(
        &mut self,
        r: &Renderer,
        s: &PreparedFormedCoupe,
        f: &Frame,
    ) -> Result<u64> {
        self.prepare_frame(r, s, f)?;
        Ok(self.publish(&r.queue, f))
    }
    /// Parent has completed ALL near/far/family preflights before any GPU write.
    pub(crate) fn publish(&mut self, queue: &wgpu::Queue, f: &Frame) -> u64 {
        let changed = self.frame.is_none_or(|old| old.weather != f.weather);
        if changed {
            queue.write_buffer(&self.weather, 0, bytemuck::cast_slice(&f.weather));
        }
        self.frame = Some(*f);
        if changed { 16 } else { 0 }
    }
    /// Must be called with `check` before parent camera/uniform/timestamp writes.
    /// Current near range, not a second retained copy, defines this cohort.
    pub fn check_camera(&self, r: &Renderer, c: &CameraUniform) -> Result<()> {
        let near = r
            .near_city_cars
            .as_ref()
            .context("formed Coupe near source missing")?;
        ensure!(
            Arc::ptr_eq(&self.near, near.token()),
            "formed Coupe foreign near cohort"
        );
        if !near.formed_pose_resources().2[COUPE].is_empty() {
            ensure!(
                self.frame
                    .is_some_and(|f| bytemuck::bytes_of(&f.camera) == bytemuck::bytes_of(c)),
                "formed Coupe coherent frame/camera missing"
            );
        }
        Ok(())
    }
    /// Caller has preflighted source/near/camera owners and bound camera0/shared3.
    /// No clone of the near binding is retained, so replacing near resources
    /// cannot keep an unaccounted old pose buffer alive through this kit.
    pub fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        near: &'a ReadyNearCityCars,
        glass: bool,
    ) -> DrawCounts {
        let (_, bind, ranges) = near.formed_pose_resources();
        let instances = ranges[COUPE].clone();
        if self.frame.is_none() || instances.is_empty() {
            return DrawCounts::default();
        }
        let range = if glass { 140508..142824 } else { 0..140508 };
        p.set_pipeline(&self.pipelines[usize::from(glass)]);
        p.set_bind_group(1, bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let own=glass.then(||near.cockpit_row(sop_core::vehicle::FourWheelClass::Coupe)).flatten().filter(|n|instances.contains(n));
        let spans=crate::city_cars::near::glazing_spans(instances.clone(),own);
        let mut counts=DrawCounts::default();for span in spans{if span.is_empty(){continue;}p.draw_indexed(range.clone(),0,span.clone());counts.draws+=1;counts.instances+=u64::from(span.end-span.start);counts.triangles+=u64::from(range.end-range.start)*u64::from(span.end-span.start)/3;}counts
    }
    pub fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        near: &'a ReadyNearCityCars,
        glass: bool,
    ) -> DrawCounts {
        let (_, bind, ranges) = near.formed_pose_resources();
        let instances = ranges[COUPE].clone();
        if self.frame.is_none() || instances.is_empty() {
            return DrawCounts::default();
        }
        let range = if glass { 140508..142824 } else { 0..140508 };
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&self.pipelines[usize::from(glass)]));
        p.set_bind_group(1, bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                let spans=crate::city_cars::near::glazing_spans(instances.clone(),None);
        let mut counts=DrawCounts::default();for span in spans{if span.is_empty(){continue;}p.draw_indexed(range.clone(),0,span.clone());counts.draws+=1;counts.instances+=u64::from(span.end-span.start);counts.triangles+=u64::from(range.end-range.start)*u64::from(span.end-span.start)/3;}counts
    }
}
pub fn validate_source(s: &PreparedFormedCoupe, l: &wgpu::Limits) -> Result<()> {
    validate_source_mode(s,l,crate::road_pose::Mode::Storage)
}
fn validate_source_mode(s:&PreparedFormedCoupe,l:&wgpu::Limits,mode:crate::road_pose::Mode)->Result<()>{
    s.check_materials()?;
    crate::city_cars::near::validate_limits_mode(l,mode)?;
    ensure!(
        s.body.class == sop_core::vehicle::FourWheelClass::Coupe
            && s.body.vertices.len() == 33578
            && s.body.indices.len() == 142824
            && s.body.bytes() == GEOMETRY_BYTES
            && s.body.draws.len() == 3
            && s.body.draws[0].indices == (0..140508)
            && s.body.draws[1].indices == (140508..141624)
            && s.body.draws[2].indices == (141624..142824)
            && s.body.draws[0].surface == sop_world::models::near_traffic::Surface::Opaque
            && s.body.draws[1..]
                .iter()
                .all(|d| d.surface == sop_world::models::near_traffic::Surface::Glazing),
        "complete formed Coupe source groups required"
    );
    ensure!(
        sop_world::asset_hash::sha256(bytemuck::cast_slice(&s.body.vertices))
            == crate::canonical_hash::digest(
                b"a5d24b7bef2a09c4e79f7adea7e4e3e0ee5d134a93a21daef65c2ab72d481856"
            )
            && sop_world::asset_hash::sha256(bytemuck::cast_slice(&s.body.indices))
                == crate::canonical_hash::digest(
                    b"e3a3c84989b0f9ce7c8e3f81d9e6b817bae29c49754de8e0353af2c0a82b30bb"
                ),
        "formed Coupe source geometry altered"
    );
    ensure!(
        l.max_buffer_size >= size_of_val(s.body.vertices.as_slice()) as u64
            && l.max_buffer_size >= size_of_val(s.body.indices.as_slice()) as u64
            && l.max_bind_groups >= 4
            && l.max_bindings_per_bind_group >= 8
            && l.max_uniform_buffers_per_shader_stage >= 4
            && l.max_uniform_buffer_binding_size >= 304
            && l.max_sampled_textures_per_shader_stage >= 5
            && l.max_samplers_per_shader_stage >= 3
            && l.max_inter_stage_shader_variables >= 13,
        "formed Coupe source material limits unsupported"
    );
    Ok(())
}
pub(crate) fn material_entries()->[wgpu::BindGroupLayoutEntry;3]{[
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
                                min_binding_size: wgpu::BufferSize::new(16),
                            },
                            count: None,
                        },
                    ]}
impl Renderer {
    pub async fn prepare_formed_coupe(&self, s: &PreparedFormedCoupe) -> Result<ReadyFormedCoupe> {
        self.prepare_formed_coupe_profile(s,crate::formed_sedan::Profile::NativeSunHemi).await
    }
    pub async fn prepare_formed_coupe_portable(&self,s:&PreparedFormedCoupe)->Result<ReadyFormedCoupe>{
        self.prepare_formed_coupe_profile(s,crate::formed_sedan::Profile::PortableSunHemi).await
    }
    async fn prepare_formed_coupe_profile(&self,s:&PreparedFormedCoupe,preparation:crate::formed_sedan::Profile)->Result<ReadyFormedCoupe>{
        ensure!(
            !cfg!(target_arch = "wasm32")||preparation==crate::formed_sedan::Profile::PortableSunHemi,
            "browser formed Coupe preparation requires explicit portable request"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        validate_source_mode(s,&self.device.limits(),mode)?;
        ensure!(
            sop_world::models::traffic::CLASSES[COUPE] == sop_core::vehicle::FourWheelClass::Coupe,
            "formed Coupe class ordering changed"
        );
        let scene = self
            .source_scene
            .as_ref()
            .context("formed Coupe requires installed source scene")?;
        self.check_source_owner(scene)?;
        let near = self
            .near_city_cars
            .as_ref()
            .context("formed Coupe requires actual near source poses")?;
        near.check(self)?;
        crate::hero_sky::validate(self,scene.profile(),&crate::city_cars::near::formed_pose_layout_entries(mode),&material_entries())?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("formed Coupe source lighting missing")?;
        let shared = if scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost {
            &self
                .shared_atmosphere
                .as_ref()
                .context("formed Coupe atmosphere missing")?
                .layout
        } else {
            light.layout()
        };
        let hatch = self
            .hatch
            .as_ref()
            .context("formed Coupe genuine registration missing")?;
        let (registration, sampler, shared_registration_bytes) = hatch.registration_resources();
        let color = self.adapter.get_texture_format_features(SCENE_FORMAT);
        crate::source_scene::validate_multisample_formats(
            color,
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            scene.sample_count(),
        )?;
        ensure!(
            color
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE),
            "formed Coupe HDR alpha blending unavailable"
        );
        let code = crate::road_pose::near(shader(scene.profile())?,mode)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("complete original formed Coupe vertices"),
                contents: bytemuck::cast_slice(&s.body.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("complete original formed Coupe three groups"),
                contents: bytemuck::cast_slice(&s.body.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let weather = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("formed Coupe actual wet snow wear16"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("formed Coupe shared plate/weather layout"),
                    entries: &self.car_environment()?.material_layout_entries(&material_entries()),
                });
        let environment = self.car_environment()?;

        let registration_view = registration.create_view(&Default::default());
        let material_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("formed Coupe genuine shared registration/weather"),
            layout: &material_layout,
            entries: &environment.binding_entries(&[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&registration_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: weather.as_entire_binding(),
                },
            ]),
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("formed Coupe shared near source layouts"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(near.formed_pose_resources().0),
                    Some(&material_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("source Coupe Phong/glass NativeSunHemi"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            });
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare(self, |glass| {
            crate::sun_shadows::Pipeline::new(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("source formed Coupe material"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(crate::city_cars::near::vertex_layout())],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(if glass == 0 {
                            "fs_opaque"
                        } else {
                            "fs_glazing"
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: if glass == 0 {
                                None
                            } else {
                                Some(wgpu::BlendState::ALPHA_BLENDING)
                            },
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(glass == 0),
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
                })
        }, street_variants::pop);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let submission = self.queue.submit([]);
        crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,std::time::Duration::from_secs(30),"formed Coupe complete GPU acknowledgement").await?;
        let validation = validation.await;
        let oom = oom.await;
        for checked in workers {
            checked.await?;
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        if let Some(error) = validation.or(oom) {
            anyhow::bail!("complete source Coupe GPU preparation: {error}");
        }
        let ready = ReadyFormedCoupe {
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            light: light.atmosphere_resources().3.clone(),
            near: near.token().clone(),
            profile: scene.profile(),preparation,
            samples: scene.sample_count(),
            vertices,
            indices,
            weather,
            material_bind,
            pipelines,
            registration: registration.clone(),
            shared_registration_bytes,
            frame: None,
            environment: environment.token.clone(),
            #[cfg(not(target_arch="wasm32"))]
            probe_sampling:environment.probe_sampling(),
        };
        ready.check(self, s)?;
        Ok(ready)
    }
}
