//! Private qualification kit. No Renderer exports, installation or coarse hiding.
#[path = "building_stone_sampler_probe.rs"]
pub mod sampler_probe;
use super::{
    building_plaster_mips::ReadyPlaster, building_stone_frame::StoneTransforms,
    building_stone_material::StoneFrame, building_stone_world::PreparedFacade,
    device_loss::DeviceLossState,
};
use anyhow::{Context, Result, ensure};
use sop_render::{
    CameraUniform,
    atmosphere::SourceSkyFrame,
    material_closure,
    shared_atmosphere::{self, AtmosphereUniform, AtmosphereView},
    shared_lighting::{self, LightingUniform},
    sky_admission::CanonicalSkyTextures,
    sky_textures,
};
use std::{num::NonZeroU64, sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
pub const WGSL: &str = include_str!("../../../shaders/building_stone_gpu.wgsl");
pub const GEOMETRY_CAP: u64 = 16 * 1024 * 1024;
pub const CPU_CAP: usize = 64 * 1024 * 1024;
pub const MAX_WALLS: usize = 64;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
pub const TARGET_USAGES: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::COPY_DST)
    .union(wgpu::TextureUsages::TEXTURE_BINDING);
pub const WAIT: Duration = Duration::from_secs(30);
#[derive(Clone, Copy)]
pub struct SharedFrame {
    camera: CameraUniform,
    light: LightingUniform,
    atmosphere: AtmosphereUniform,
}
impl SharedFrame {
    /// Exact immutable queue.write_buffer payloads; cold probe receipts need no
    /// GPU readback or reconstructed decimal uniforms to identify their inputs.
    pub fn upload_payloads(&self) -> [&[u8]; 3] {
        [
            bytemuck::bytes_of(&self.camera),
            self.light.bytes(),
            self.atmosphere.bytes(),
        ]
    }
    pub fn from_sky(sky: &SourceSkyFrame, view: AtmosphereView) -> Result<Self> {
        ensure!(
            !sky.atmosphere.show_dome,
            "first stone reference uses explicit no-dome diagnostic background"
        );
        Ok(Self {
            camera: *view.camera(),
            light: LightingUniform::from_snapshot(&sky.lighting)?,
            atmosphere: AtmosphereUniform::from_sky_frame(sky, view)?,
        })
    }
}
fn uniform_entry(
    binding: u32,
    bytes: u64,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(bytes),
        },
        count: None,
    }
}
fn buffer(device: &wgpu::Device, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytes,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}
#[allow(clippy::too_many_arguments)] // Cold descriptor fields stay explicit.
fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    bytes: &[u8],
    row: u32,
) -> wgpu::Texture {
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &t,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    t
}
fn finish<'a>(
    device: &'a wgpu::Device,
    queue: &wgpu::Queue,
    loss: &'a DeviceLossState,
    owner: &'a Arc<()>,
    validation: wgpu::ErrorScopeGuard,
    oom: wgpu::ErrorScopeGuard,
) -> impl std::future::Future<Output = Result<()>> + 'a {
    let submission = queue.submit([]);
    let validation = validation.pop();
    let oom = oom.pop();
    async move {
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(WAIT),
            })
            .context("bounded stone resource preparation")?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "stone GPU preparation errors: {validation:?} {oom:?}"
        );
        Ok(())
    }
}

pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    shared_atmosphere::validate_limits(l)?;
    ensure!(
        l.max_uniform_buffer_binding_size >= 320
            && l.max_uniform_buffers_per_shader_stage >= 6
            && l.max_samplers_per_shader_stage >= 5
            && l.max_sampled_textures_per_shader_stage >= 8
            && l.max_vertex_buffers >= 2
            && l.max_vertex_attributes >= 6
            && l.max_vertex_buffer_array_stride >= 44
            && l.max_inter_stage_shader_variables >= 7
            && l.max_color_attachments >= 1
            && l.max_color_attachment_bytes_per_sample >= 16,
        "stone family aggregate limits unsupported"
    );
    Ok(())
}
pub fn validate_formats(adapter: &wgpu::Adapter) -> Result<()> {
    shared_lighting::validate_formats(
        adapter.get_texture_format_features(wgpu::TextureFormat::Rg16Float),
        adapter.get_texture_format_features(wgpu::TextureFormat::R8Unorm),
    )?;
    shared_atmosphere::validate_formats(
        adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
        adapter.get_texture_format_features(wgpu::TextureFormat::R8Unorm),
    )?;
    for format in [
        wgpu::TextureFormat::Rgba16Float,
        wgpu::TextureFormat::Rgba32Float,
        DEPTH,
    ] {
        ensure!(
            adapter
                .get_texture_format_features(format)
                .allowed_usages
                .contains(TARGET_USAGES),
            "source stone target format/usages unavailable: {format:?}"
        );
    }
    Ok(())
}

/// The probe's genuine complete shared group3. The production bridge is separate;
/// this uses existing exact layout/constants, not fabricated dormant textures.
pub struct ReadyShared {
    loss: DeviceLossState,
    owner: Arc<()>,
    token: Arc<()>,
    camera: wgpu::Buffer,
    light: wgpu::Buffer,
    atmosphere: wgpu::Buffer,
    pub camera_layout: wgpu::BindGroupLayout,
    pub camera_bind: wgpu::BindGroup,
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    _textures: [wgpu::Texture; 4],
    _samplers: [wgpu::Sampler; 2],
}
impl ReadyShared {
    pub const fn payload_bytes() -> u64 {
        80 + 128 + 304 + 1024 + 65536 + 17_774_400 + 65536
    }
    pub async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        bank: &CanonicalSkyTextures,
        initial: &SharedFrame,
    ) -> Result<Self> {
        ensure!(
            !cfg!(target_arch = "wasm32"),
            "private source stone GPU preparation is Native-only; browser gate is independent"
        );
        validate_limits(&device.limits())?;
        validate_formats(adapter)?;
        ensure!(
            bank.version().id() == "three187-chrome158-cloud-bank-v1",
            "stone shared canonical bank version"
        );
        loss.poll_and_check(device, owner)?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = buffer(
            device,
            "stone coherent Camera80",
            bytemuck::bytes_of(&initial.camera),
        );
        let light = buffer(device, "stone shared Lighting128", initial.light.bytes());
        let atmosphere = buffer(
            device,
            "stone shared Atmosphere304",
            initial.atmosphere.bytes(),
        );
        let dfg = texture(
            device,
            queue,
            "exact authored DFG",
            16,
            16,
            wgpu::TextureFormat::Rg16Float,
            material_closure::DFG_HALF,
            64,
        );
        let cloud = texture(
            device,
            queue,
            "exact source cloud",
            256,
            256,
            wgpu::TextureFormat::R8Unorm,
            shared_lighting::CLOUD_R8,
            256,
        );
        let bank = texture(
            device,
            queue,
            "canonical actual source bank",
            2760,
            1610,
            wgpu::TextureFormat::Rgba8Unorm,
            bank.bank_rgba(),
            2760 * 4,
        );
        let noise = texture(
            device,
            queue,
            "shared canonical source NOISE",
            256,
            256,
            wgpu::TextureFormat::R8Unorm,
            sky_textures::NOISE_R8,
            256,
        );
        let views = [
            dfg.create_view(&Default::default()),
            cloud.create_view(&Default::default()),
            bank.create_view(&Default::default()),
            noise.create_view(&Default::default()),
        ];
        let samplers = [
            device.create_sampler(&shared_lighting::sampler(false)),
            device.create_sampler(&shared_lighting::sampler(true)),
        ];
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unchanged Camera80 layout"),
            entries: &[uniform_entry(0, 80, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stone Camera80"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unchanged shared atmosphere group3"),
            entries: &shared_atmosphere::layout_entries(),
        });
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: light.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&views[0]),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&samplers[0]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&views[1]),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&samplers[1]),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: atmosphere.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&views[2]),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&views[3]),
            },
        ];
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("complete shared source resources"),
            layout: &layout,
            entries: &entries,
        });
        finish(device, queue, loss, owner, validation, oom).await?;
        Ok(Self {
            loss: loss.clone(),
            owner: owner.clone(),
            token: Arc::new(()),
            camera,
            light,
            atmosphere,
            camera_layout,
            camera_bind,
            layout,
            bind,
            _textures: [dfg, cloud, bank, noise],
            _samplers: samplers,
        })
    }
    pub fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner),
            "foreign stone shared owner"
        );
        self.loss.check_owner(owner)
    }
    pub fn upload(&self, queue: &wgpu::Queue, owner: &Arc<()>, frame: &SharedFrame) -> Result<()> {
        self.check(owner)?;
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&frame.camera));
        queue.write_buffer(&self.light, 0, frame.light.bytes());
        queue.write_buffer(&self.atmosphere, 0, frame.atmosphere.bytes());
        Ok(())
    }
}

pub const ENTRIES: [&str; 9] = [
    "fs_hdr",
    "fs_coverage",
    "fs_color",
    "fs_emissive",
    "fs_normal_geometry",
    "fs_normal_relief_view",
    "fs_plaster",
    "fs_plaster_uv_footprint",
    "fs_depth_ao",
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeometryBytes {
    pub gpu: u64,
    pub cpu: usize,
    pub empty: usize,
    pub buffers: usize,
}
pub fn geometry_plan(walls: &[PreparedFacade], limits: &wgpu::Limits) -> Result<GeometryBytes> {
    ensure!(
        !walls.is_empty() && walls.len() <= MAX_WALLS,
        "stone packet count cap"
    );
    let mut p = GeometryBytes {
        gpu: 0,
        cpu: 0,
        empty: 0,
        buffers: 0,
    };
    for wall in walls {
        let s = wall.stone();
        ensure!(
            s.vertices().len() == s.attributes().len() && s.indices().len() % 3 == 0,
            "stone stream/index mismatch"
        );
        for n in [
            s.vertices().len() * 44,
            s.attributes().len() * 36,
            s.indices().len() * 4,
        ] {
            ensure!(
                n as u64 <= limits.max_buffer_size,
                "stone stream exceeds actual GPU buffer limit"
            );
            p.gpu = p
                .gpu
                .checked_add(n as u64)
                .context("stone geometry overflow")?;
        }
        p.cpu = p
            .cpu
            .checked_add(wall.accounting().retained_bytes)
            .context("stone CPU overflow")?;
        if s.indices().is_empty() {
            p.empty += 1;
        } else {
            p.buffers += 3;
        }
    }
    ensure!(
        p.gpu <= GEOMETRY_CAP && p.cpu <= CPU_CAP,
        "stone cumulative geometry/complete CPU budget"
    );
    Ok(p)
}
struct Wall {
    source: PreparedFacade,
    buffers: Option<[wgpu::Buffer; 3]>,
    count: u32,
}
pub struct ReadyStone {
    loss: DeviceLossState,
    owner: Arc<()>,
    shared: Arc<()>,
    walls: Vec<Wall>,
    plan: GeometryBytes,
    transforms: wgpu::Buffer,
    frame: wgpu::Buffer,
    material_bind: wgpu::BindGroup,
    transform_bind: wgpu::BindGroup,
    pipelines: [wgpu::RenderPipeline; 9],
    _plaster: ReadyPlaster,
    _samplers: [wgpu::Sampler; 2],
}
impl ReadyStone {
    #[allow(clippy::too_many_arguments)] // Explicit owner/device/source preparation boundary.
    pub async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        shared: &ReadyShared,
        plaster: ReadyPlaster,
        walls: Vec<PreparedFacade>,
        initial: &StoneTransforms,
        frame: &StoneFrame,
    ) -> Result<Self> {
        validate_limits(&device.limits())?;
        validate_formats(adapter)?;
        let plan = geometry_plan(&walls, &device.limits())?;
        initial.validate()?;
        shared.check(owner)?;
        plaster.check_owner(owner)?;
        loss.poll_and_check(device, owner)?;
        let counts = walls
            .iter()
            .map(|w| u32::try_from(w.stone().indices().len()).context("stone index count"))
            .collect::<Result<Vec<_>>>()?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let transforms = buffer(device, "StoneTransforms320 (160 hot)", initial.bytes());
        let frame = buffer(device, "StoneFrame32", bytemuck::bytes_of(frame));
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stone source material family"),
            entries: &[
                uniform_entry(0, 32, wgpu::ShaderStages::FRAGMENT),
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let transform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stone literal transforms"),
            entries: &[uniform_entry(0, 320, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let samplers = [
            device.create_sampler(&super::building_plaster_mips::material_sampler()),
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("exact source NOISE repeat/linear/nearest/LOD32"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Nearest,
                lod_min_clamp: 0.,
                lod_max_clamp: 32.,
                anisotropy_clamp: 1,
                ..Default::default()
            }),
        ];
        let view = plaster.texture().create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            ..Default::default()
        });
        let material_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained source stone material"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&samplers[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&samplers[1]),
                },
            ],
        });
        let transform_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained stone transform binding"),
            layout: &transform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: transforms.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("literal source stone candidate (unqualified)"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stone scoped layout; Camera80/group3 unchanged"),
            bind_group_layouts: &[
                Some(&shared.camera_layout),
                Some(&material_layout),
                Some(&transform_layout),
                Some(&shared.layout),
            ],
            immediate_size: 0,
        });
        let a0 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 24,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 4,
            },
        ];
        let a1 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 16,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 32,
                shader_location: 5,
            },
        ];
        let layouts = [
            wgpu::VertexBufferLayout {
                array_stride: 44,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &a0,
            },
            wgpu::VertexBufferLayout {
                array_stride: 36,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &a1,
            },
        ]
        .map(Some);
        let pipelines = std::array::from_fn(|i| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(ENTRIES[i]),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &layouts,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(ENTRIES[i]),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: if i == 0 {
                            wgpu::TextureFormat::Rgba16Float
                        } else {
                            wgpu::TextureFormat::Rgba32Float
                        },
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let walls = walls
            .into_iter()
            .zip(counts)
            .map(|(source, count)| {
                let s = source.stone();
                let buffers = if count == 0 {
                    None
                } else {
                    Some([
                        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("stone Vertex44 exact"),
                            contents: bytemuck::cast_slice(s.vertices()),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("stone facade36 exact"),
                            contents: bytemuck::cast_slice(s.attributes()),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("stone source triangle order"),
                            contents: bytemuck::cast_slice(s.indices()),
                            usage: wgpu::BufferUsages::INDEX,
                        }),
                    ])
                };
                Wall {
                    source,
                    buffers,
                    count,
                }
            })
            .collect();
        finish(device, queue, loss, owner, validation, oom).await?;
        Ok(Self {
            loss: loss.clone(),
            owner: owner.clone(),
            shared: shared.token.clone(),
            walls,
            plan,
            transforms,
            frame,
            material_bind,
            transform_bind,
            pipelines,
            _plaster: plaster,
            _samplers: samplers,
        })
    }
    pub fn plan(&self) -> GeometryBytes {
        self.plan
    }
    pub fn payload_bytes(&self) -> u64 {
        self.plan.gpu + super::building_plaster_base::MIP_BYTES + 320 + 32
    }
    pub fn source(&self, i: usize) -> Result<&PreparedFacade> {
        Ok(&self.walls.get(i).context("stone packet index")?.source)
    }
    pub fn check(&self, owner: &Arc<()>, shared: &ReadyShared) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner) && Arc::ptr_eq(&self.shared, &shared.token),
            "foreign/stale stone renderer/shared generation"
        );
        shared.check(owner)?;
        self.loss.check_owner(owner)
    }
    pub fn upload(
        &self,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        shared: &ReadyShared,
        transforms: &StoneTransforms,
        frame: &StoneFrame,
    ) -> Result<()> {
        self.check(owner, shared)?;
        transforms.validate()?;
        queue.write_buffer(&self.transforms, 0, transforms.hot_bytes());
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(frame));
        Ok(())
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        owner: &Arc<()>,
        shared: &'a ReadyShared,
        index: usize,
        kind: usize,
    ) -> Result<()> {
        self.check(owner, shared)?;
        let wall = self.walls.get(index).context("stone packet index")?;
        let buffers = wall
            .buffers
            .as_ref()
            .context("explicit source packet has zero stone; no draw capability")?;
        let pipeline = self.pipelines.get(kind).context("stone diagnostic kind")?;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &shared.camera_bind, &[]);
        pass.set_bind_group(1, &self.material_bind, &[]);
        pass.set_bind_group(2, &self.transform_bind, &[]);
        pass.set_bind_group(3, &shared.bind, &[]);
        pass.set_vertex_buffer(0, buffers[0].slice(..));
        pass.set_vertex_buffer(1, buffers[1].slice(..));
        pass.set_index_buffer(buffers[2].slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..wall.count, 0, 0..1);
        Ok(())
    }
}
