//! Complete procedural Source fire_engine pages, real livery and authored wheel
//! parts. One shared GPU family serves actual service/owned/loose full IDs.
crate::antialiasing::visit::fields!(ReadyFireEngines; opaque, glass, led, halo; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    Renderer,
    diagnostics::DrawStats,
    hatch::{ExternalWheels, HatchPose},
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
use sop_world::models::{ModelIdentity, fire_service::PreparedFire};
use std::{mem::size_of, ops::Range, sync::Arc};
pub const POSE_BYTES:usize=464;
pub const ENVIRONMENT_CPU_BYTES:usize=2*size_of::<Arc<()>>();
pub const CAPACITY: usize = 1024;
/// Cold actual GPU preparation: authored avatar upload64MiB, canonical
/// 2048x1024 lossless livery decode/mip staging32MiB, role rows/wrappers32MiB.
/// Native holds this same-cache credit before either preparation allocates.
pub const PREPARATION_CPU_BYTES: usize = 128 * 1024 * 1024;
const GPU_BYTES: u64 = 64 * 1024 * 1024;
#[derive(serde::Serialize)]
pub struct Status<'a> {
    pub ids: &'a [u64],
    pub sequence: u64,
    pub buffers: u64,
    pub textures: u64,
    pub cpu: usize,
}
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    pub pose: HatchPose,
    pub external: Option<ExternalWheels>,
    pub street: bool,
    pub hide_glass: bool,
    pub burnt: bool,
    pub flash: [f32; 2],
    pub dents: crate::city_cars::near::dents::Dents,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    paint: [f32; 4],
    roll: [f32; 4],
    level: [f32; 4],
    shift: [f32; 4],
    wheels: [[f32; 4]; 4],
    control: [f32; 4],
    blows:crate::city_cars::near::dents::Dents,
}
const _: () = assert!(size_of::<Packed>() == POSE_BYTES);
fn buffer_bytes(source: &PreparedFire) -> u64 {
    (source.indices(false).len()
        + source.indices(true).len()
        + source.vertices(false).len()
        + source.vertices(true).len()
        + CAPACITY * 2 * size_of::<Packed>()
        + size_of::<Mounts>()) as u64
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Mounts {
    centres: [[f32; 4]; 8],
}
pub struct ReadyFireEngines {
    environment:Arc<()>,
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: [wgpu::Buffer; 2],
    indices: [wgpu::Buffer; 2],
    poses: wgpu::Buffer,
    _mounts: wgpu::Buffer,
    _texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    opaque: crate::sun_shadows::Pipeline,
    glass: crate::sun_shadows::Pipeline,
    led: crate::antialiasing::Pipeline,
    halo: crate::antialiasing::Pipeline,
    geometry: [Vec<(Range<u32>, usize)>; 2],
    rows: Vec<Packed>,
    ids: Vec<u64>,
    identity_scratch: Vec<u64>,
    ranges: [Range<u32>; 4],
    beacons: [Range<u32>; 2],
    buffers: u64,
    textures: u64,
    sequence: u64,
}
impl ReadyFireEngines {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(Arc::ptr_eq(&self.environment,&r.car_environment()?.token),"fire car environment owner replaced");
        let scene = r.source_scene.as_ref().context("fire Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "fire device/Source scene owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.rows.is_empty() {
            return;
        }
        stats.fire_engine_instances += self.ids.len() as u64;
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_bind_group(3, shared, &[]);
        for material in 0..2 {
            p.set_pipeline(if material == 0 {
                &self.opaque
            } else {
                &self.glass
            });
            for street in 0..2 {
                let instances = &self.ranges[street * 2 + material];
                if instances.is_empty() {
                    continue;
                }
                p.set_vertex_buffer(0, self.vertices[street].slice(..));
                p.set_index_buffer(self.indices[street].slice(..), wgpu::IndexFormat::Uint32);
                for (range, m) in &self.geometry[street] {
                    if *m == material {
                        p.draw_indexed(range.clone(), 0, instances.clone());
                        stats.actor_draws += 1;
                        stats.triangles += u64::from(range.end - range.start)
                            * u64::from(instances.end - instances.start)
                            / 3;
                    }
                }
            }
        }
        // Reuse the same actual body row and Source eight-lamp recipe. Hidden
        // pulses produce no fragments; there is no second body or pose clock.
        for (pipeline, vertices) in [(&self.led, 36), (&self.halo, 6)] {
            p.set_pipeline(pipeline);
            for rows in &self.beacons {
                if !rows.is_empty() {
                    let instances = rows.start * 6..rows.end * 6;
                    p.draw(0..vertices, instances.clone());
                    stats.actor_draws += 1;
                    stats.triangles +=
                        u64::from(vertices / 3) * u64::from(instances.end - instances.start);
                }
            }
        }
    }
    pub(crate) fn draw_vehicle_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
        pass: crate::sun_shadows::VehicleShadow,
    ) {
        if self.rows.is_empty() {
            return;
        }
        stats.fire_engine_instances += self.ids.len() as u64;
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        for material in pass.materials() {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if material == 0 {
                &self.opaque
            } else {
                &self.glass
            }));
            for street in 0..2 {
                let instances = &self.ranges[street * 2 + material];
                if instances.is_empty() {
                    continue;
                }
                p.set_vertex_buffer(0, self.vertices[street].slice(..));
                p.set_index_buffer(self.indices[street].slice(..), wgpu::IndexFormat::Uint32);
                for (range, m) in &self.geometry[street] {
                    if *m == material {
                        p.draw_indexed(range.clone(), 0, instances.clone());
                        stats.actor_draws += 1;
                        stats.triangles += u64::from(range.end - range.start)
                            * u64::from(instances.end - instances.start)
                            / 3;
                    }
                }
            }
        }
    }
    fn update(&mut self, source: &PreparedFire, input: &[Instance]) -> Result<()> {
        ensure!(
            source.owns(&self.asset) && input.len() <= CAPACITY && self.sequence < u64::MAX,
            "fire body/frame owner/capacity"
        );
        self.identity_scratch.clear();
        for i in input {
            i.pose.validate()?;
            i.dents.validate()?;
            ensure!(
                i.flash.into_iter().all(|v| v == 0. || v == 1.),
                "fire actual Source flash"
            );
            i.external.unwrap_or_default().validate()?;
            self.identity_scratch.push(i.id.encoded());
        }
        self.identity_scratch.sort_unstable_by_key(|id| *id as u32);
        ensure!(
            self.identity_scratch
                .windows(2)
                .all(|p| p[0] as u32 != p[1] as u32),
            "duplicate fire body full ID/generation slot"
        );
        self.rows.clear();
        self.ids.clear();
        for street in [false, true] {
            for glass in [false, true] {
                let first = self.rows.len() as u32;
                for i in input
                    .iter()
                    .filter(|i| {
                        i.street == street
                            && !(glass && i.hide_glass)
                            && i.flash.into_iter().any(|v| v > 0.)
                    })
                    .chain(input.iter().filter(|i| {
                        i.street == street
                            && !(glass && i.hide_glass)
                            && !i.flash.into_iter().any(|v| v > 0.)
                    }))
                {
                    let p = i.pose;
                    self.rows.push(Packed {
                        blows:i.dents,
                        model: p.model,
                        paint: p.paint,
                        roll: p.roll,
                        level: p.level,
                        shift: p.shift,
                        wheels: i.external.unwrap_or_default().values,
                        control: [
                            f32::from(street) + 2. * f32::from(i.burnt),
                            f32::from(glass),
                            i.flash[0],
                            i.flash[1],
                        ],
                    });
                    if !glass {
                        self.ids.push(i.id.encoded());
                    }
                }
                if !glass {
                    let lit = input
                        .iter()
                        .filter(|i| i.street == street && i.flash.into_iter().any(|v| v > 0.))
                        .count() as u32;
                    self.beacons[usize::from(street)] = first..first + lit;
                }
                self.ranges[usize::from(street) * 2 + usize::from(glass)] =
                    first..self.rows.len() as u32;
            }
        }
        self.sequence += 1;
        Ok(())
    }
}
pub fn shader() -> Result<String> {
    let s = source_shaders::vehicle_atmosphere()?;
    let at = s
        .find("@vertex fn vs_main")
        .context("fire Source shader seam")?;
    Ok(format!(
        "{}\n{}\n{}\n{}\n{}",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        crate::city_cars::near::dents::WGSL.replace("@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;", "").replace("dents_bank[instance].rows","fire_poses[instance].blows.rows"),
        include_str!("fire_service.wgsl"),
        crate::car_environment::frame::wgsl(),crate::source_wear::WGSL
    ))
}
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    kind: u8,
    body_depth: &std::sync::OnceLock<wgpu::RenderPipeline>,
) -> crate::sun_shadows::ResponderPass {
    let glass = kind == 1;
    let effect = kind >= 2;
    let halo = kind == 3;
    const ATTR: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32,5=>Float32x2,6=>Float32];
    crate::sun_shadows::ResponderPass::prepare(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source complete fire_engine body"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(match kind {
                    2 => "vs_fire_led",
                    3 => "vs_fire_halo",
                    _ => "vs_fire",
                }),
                compilation_options: Default::default(),
                buffers: if effect {
                    &[]
                } else {
                    &[Some(wgpu::VertexBufferLayout {
                        array_stride: 64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTR,
                    })]
                },
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(match kind {
                    2 => "fs_fire_led",
                    3 => "fs_fire_halo",
                    _ => "fs_fire",
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: (glass || halo).then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!glass && !halo),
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
        }, (!effect).then_some(body_depth))
}
impl Renderer {
    pub fn fire_engine_gpu_bytes(&self,source:&PreparedFire)->Result<crate::avatar::AvatarGpuBytes>{
        let reader=image::ImageReader::new(std::io::Cursor::new(source.livery())).with_guessed_format()?;
        let (w,h)=reader.into_dimensions()?;
        ensure!(w>0&&h>0&&w<=4096&&h<=4096&&u64::from(w)*u64::from(h)<=2_097_152,"actual service livery quote dimensions");
        let textures=self.picture_quote([w,h],true)?.texture_bytes;
        let buffers=buffer_bytes(source);
        ensure!(buffers+textures<=GPU_BYTES,"actual service retained family ceiling");
        Ok(crate::avatar::AvatarGpuBytes{buffers,textures})
    }
    pub fn fire_engine_queue_bytes(&self)->u64{(CAPACITY*2*size_of::<Packed>())as u64}
    pub fn fire_beacon_faces(&self)->usize{self.fire_service.as_ref().map_or(0,|p|p.beacons.iter().flat_map(|r|p.rows[r.start as usize..r.end as usize].iter()).map(|r|3*usize::from(r.control[2]>0.)+3*usize::from(r.control[3]>0.)).sum())}

    pub async fn prepare_fire_engines(&self, source: &PreparedFire) -> Result<ReadyFireEngines> {
        let environment=self.car_environment()?;
        let limits=self.device.limits();
        ensure!(limits.max_inter_stage_shader_variables>=13&&limits.max_sampled_textures_per_shader_stage>=13&&limits.max_samplers_per_shader_stage>=6,"fire shared environment adapter limits");
        let scene = self
            .source_scene
            .as_ref()
            .context("fire_engine actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "fire_engine coherent Source profile"
        );
        // Check real encoded image dimensions before decoding/allocating pixels.
        let reader =
            image::ImageReader::new(std::io::Cursor::new(source.livery())).with_guessed_format()?;
        let (w, h) = reader.into_dimensions()?;
        ensure!(
            w > 0
                && h > 0
                && w <= 4096
                && h <= 4096
                && w <= self.device.limits().max_texture_dimension_2d
                && h <= self.device.limits().max_texture_dimension_2d
                && u64::from(w) * u64::from(h) <= 2_097_152,
            "fire_engine livery dimensions"
        );
        let image = image::load_from_memory(source.livery())?.to_rgba8();
        let pixels=image.into_raw();
        let picture=self.picture(&pixels,[w,h],true)?;
        let image_quote=picture.quote;
        let mip_levels = w.max(h).ilog2() + 1;
        let textures = image_quote.texture_bytes;
        let buffers = buffer_bytes(source);
        let retained = self.fire_service.as_ref().map_or(0, |p| p.buffers + p.textures);
        let upload = (if image_quote.size==[w,h]{textures}else{image_quote.queue_bytes}).max(source.vertices(false).len().max(source.vertices(true).len()) as u64);
        ensure!(
            retained + buffers + textures + upload <= GPU_BYTES
                && (CAPACITY * 2 * size_of::<Packed>()) as u64
                    <= self.device.limits().max_storage_buffer_binding_size,
            "fire_engine retained GPU invoice"
        );
        let source_shader = shader()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = [false, true]
            .map(|street| {
                crate::buffer_upload::create(
                    &self.device,
                    "authentic complete fire_engine Source page",
                    source.vertices(street),
                    wgpu::BufferUsages::VERTEX,
                )
                .map_err(anyhow::Error::from)
            })
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let vertices: [wgpu::Buffer; 2] = vertices
            .try_into()
            .map_err(|_| anyhow::anyhow!("fire_engine page cardinality"))?;
        let indices = [false, true]
            .map(|street| {
                crate::buffer_upload::create(
                    &self.device,
                    "actual Fire Source indices",
                    source.indices(street),
                    wgpu::BufferUsages::INDEX,
                )
            })
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let indices: [wgpu::Buffer; 2] = indices
            .try_into()
            .map_err(|_| anyhow::anyhow!("Fire index page cardinality"))?;
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shared fire_engine actual instance poses"),
            size: (CAPACITY * 2 * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mounts = Mounts {
            centres: std::array::from_fn(|i| {
                let v = if i < 4 {
                    source.metadata.visual_wheels.overhead.centres[i]
                } else {
                    source.metadata.visual_wheels.street.centres[i - 4]
                };
                [v[0] as f32, v[1] as f32, v[2] as f32, 0.]
            }),
        };
        let mounts = crate::buffer_upload::create(
            &self.device,
            "actual Source fire_engine visual axles",
            bytemuck::bytes_of(&mounts),
            wgpu::BufferUsages::UNIFORM,
        )?;
        let texture=if image_quote.size==[w,h]{
        picture.full_chain();
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("authentic fire_engine livery"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let filter = crate::srgb_mip::Filter::new();
        let mut pixels = pixels;
        let (mut mw, mut mh) = (w, h);
        for mip in 0..mip_levels {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mw * 4),
                    rows_per_image: Some(mh),
                },
                wgpu::Extent3d {
                    width: mw,
                    height: mh,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < mip_levels {
                pixels = filter.downsample(&pixels, mw, mh);
                mw = (mw / 2).max(1);
                mh = (mh / 2).max(1);
            }
        }
        texture
        }else{picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb)};
        let view = texture.create_view(&Default::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source fire_engine livery"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        (CAPACITY * 2 * size_of::<Packed>()) as u64,
                    ),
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
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<Mounts>() as u64),
                },
                count: None,
            },
        ];
        let bind_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fire shared body/livery/axles"),
                entries: &entries,
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fire source body bind"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: mounts.as_entire_binding(),
                },
            ],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("fire Source atmosphere")?
            .layout;
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("fire coherent Source"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&bind_layout),
                    Some(&environment.layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let shader = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("actual Source fire_engine materials/wheels"),
                source: wgpu::ShaderSource::Wgsl(source_shader.into()),
            });
        use crate::antialiasing::street_variants;
        let body_depth = std::sync::OnceLock::new();
        use crate::sun_shadows::ResponderPass::{Body, Light};
        let (passes, workers) = street_variants::prepare_blends(
            self,
            2,
            |slot| pipeline(self, &shader, &layout, scene.sample_count(), slot as u8, &body_depth),
            street_variants::pop,
        );
        let [Body(opaque), Body(glass), Light(led), Light(halo)] = passes
            else { unreachable!("two body and two beacon slots") };
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        for errors in workers {
            errors.await?;
        }
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("fire_engine GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(ReadyFireEngines {
            environment:environment.token.clone(),
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            _mounts: mounts,
            _texture: texture,
            bind,
            opaque,
            glass,
            led,
            halo,
            geometry: std::array::from_fn(|i| {
                source.metadata.pages[i]
                    .part
                    .groups
                    .iter()
                    .map(|g| (g.start as u32..(g.start + g.count) as u32, g.material))
                    .collect()
            }),
            rows: Vec::with_capacity(CAPACITY * 2),
            ids: Vec::with_capacity(CAPACITY),
            identity_scratch: Vec::with_capacity(CAPACITY),
            ranges: std::array::from_fn(|_| 0..0),
            beacons: std::array::from_fn(|_| 0..0),
            buffers,
            textures,
            sequence: 0,
        })
    }
    pub fn install_fire_engines(
        &mut self,
        ready: ReadyFireEngines,
        source: &PreparedFire,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "fire asset install owner");
        self.fire_service = Some(ready);
        Ok(())
    }
    pub fn fire_engines_ready(&self, source: &PreparedFire) -> bool {
        self.fire_service
            .as_ref()
            .is_some_and(|p| p.check(self).is_ok() && source.owns(&p.asset))
    }
    /// Only a current accepted actual body picture authorizes its light pools.
    /// Readonly: this exact City ID is published and a published body row sits
    /// at exactly `model` (Source CarPool.matrixOf consumers).
    pub fn fire_engine_body_drawn(&self, id: CityActorId, model: [[f32; 4]; 4]) -> Result<bool> {
        let Some(p) = &self.fire_service else {
            return Ok(false);
        };
        p.check(self)?;
        Ok(p.ids.contains(&id.encoded()) && p.rows.iter().any(|r| r.model == model))
    }
    pub fn fire_engine_light_picture(&self, id: CityActorId) -> Result<bool> {
        let Some(p) = &self.fire_service else {
            return Ok(false);
        };
        p.check(self)?;
        Ok(p.ids.contains(&id.encoded()))
    }
    pub fn update_fire_engines(&mut self, source: &PreparedFire, input: &[Instance]) -> Result<()> {
        ensure!(self.fire_engines_ready(source), "fire body GPU owner");
        let p = self.fire_service.as_mut().unwrap();
        p.update(source, input)?;
        if !p.rows.is_empty() {
            self.queue
                .write_buffer(&p.poses, 0, bytemuck::cast_slice(&p.rows));
        }
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Fire, input.iter().map(|i| {
            let bounds = source.metadata.pages[usize::from(i.street)].part.bounds;
            crate::dlss_nr::Actor::new(i.id.encoded(), 0, i.pose.model, bounds.map(|p| p.map(|x| x as f32)))
        }));
        Ok(())
    }
    pub fn clear_fire_engines(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Fire, []);
        if let Some(p) = &mut self.fire_service {
            p.rows.clear();
            p.ids.clear();
            p.ranges.fill(0..0);
        }
    }
    /// Last successfully published opaque body rows for this exact City ID.
    pub fn fire_engine_draw_dents(&self, id: u64) -> Option<crate::city_cars::near::dents::Dents> {
        let p = self.fire_service.as_ref()?;
        p.ids.iter().zip(p.rows.iter().filter(|row| row.control[1] < 0.5))
            .find_map(|(&key, row)| (key == id).then_some(row.blows))
    }
    pub fn fire_engine_status(&self) -> Option<Status<'_>> {
        self.fire_service.as_ref().map(|p| Status {
            ids: &p.ids,
            sequence: p.sequence,
            buffers: p.buffers,
            textures: p.textures,
            cpu: size_of::<ReadyFireEngines>()
                + p.rows.capacity() * size_of::<Packed>()
                + (p.ids.capacity() + p.identity_scratch.capacity()) * 8
                + p.geometry
                    .iter()
                    .map(|g| g.capacity() * size_of::<(Range<u32>, usize)>())
                    .sum::<usize>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_fire_prepaid_buffers_include_both_index_pages() {
        let source = PreparedFire::prepare().unwrap();
        // The authenticated model pins both page counts. Check the actual
        // uploads against those counts independently of the slice lengths.
        let mut invoice = CAPACITY * 2 * POSE_BYTES + size_of::<Mounts>();
        for page in &source.metadata.pages {
            let vertices = page.part.vertices * page.part.vertex_stride;
            let indices = page.part.indices * size_of::<u32>();
            assert_eq!(source.vertices(page.street).len(), vertices);
            assert_eq!(source.indices(page.street).len(), indices);
            invoice += vertices + indices;
        }
        assert_eq!(buffer_bytes(&source), invoice as u64);
        assert!(buffer_bytes(&source) < GPU_BYTES);
    }
}
