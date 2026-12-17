//! Optional Source beta volumes. Existing opaque depth is sampled ONLY in a
//! separate pass without that depth attachment; default sheets remain intact.
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    local_mist::{self, Vertex},
};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
};
pub const GPU_ALLOWANCE_BYTES: u64 = 735032;
#[derive(Default, serde::Serialize)]
pub struct Status {
    pub sampled_depth_available: bool,
    pub samples: u32,
    pub stored_depth_sample: u32,
    pub token: u64,
    pub flushed: u64,
    pub epoch: u32,
    pub banks: usize,
    pub current_owner: bool,
    pub gpu_allowance_bytes: u64,
    pub cpu_allowance_bytes: usize,
}
const FRAME_BYTES: u64 = 128;
const WGSL: &str = include_str!("../../../shaders/local_mist.wgsl");
const _: () = assert!(crate::street_lamps::WGSL.len() >= WGSL.len());
pub const GPU_RETAINED_BYTES:u64=(local_mist::VERTICES*52*2+local_mist::INDICES*2+local_mist::NOISE_BYTES)as u64+FRAME_BYTES;
pub const RETAINED_CPU_BYTES:usize=size_of::<Option<Ready>>()+2*size_of::<Option<wgpu::BindGroup>>()+local_mist::VERTICES*52+size_of::<MapIndex>()+16;
pub const PREPARATION_CPU_BYTES:usize=local_mist::NOISE_BYTES+local_mist::INDICES*2+3*(WGSL.len()+crate::street_lamps::WGSL.len()+256);
pub const CPU_BYTES:usize=RETAINED_CPU_BYTES+PREPARATION_CPU_BYTES;
pub const PORTABLE_PREPARATION_CPU_BYTES:usize=PREPARATION_CPU_BYTES+crate::shadow_quality::SHADER_CPU_BYTES;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Sheets,
    Volume,
}
impl std::str::FromStr for Mode {
    type Err = String;
    fn from_str(v: &str) -> std::result::Result<Self, Self::Err> {
        match v {
            "sheets" => Ok(Self::Sheets),
            "volume" => Ok(Self::Volume),
            _ => Err("mist mode must be sheets or volume".into()),
        }
    }
}
impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sheets => "sheets",
            Self::Volume => "volume",
        })
    }
}
/// Source localmist.ts per-frame parameters, independent of bank geometry.
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    pub density:f64, pub edge:f64, pub noise_size:f64, pub speed:f64, pub steps:f64,
}
impl Volume {
    pub const SOURCE: Self = Self {density:0.28,edge:0.25,noise_size:8.,speed:0.35,steps:12.};
}
#[derive(Clone, Copy, Debug)]
pub struct Sheets {
    pub most:f64, pub from:f64, pub soft:f64, pub bank_size:f64, pub wisp_size:f64,
    pub fine_size:f64, pub bank_share:f64, pub wisp_share:f64, pub low:f64,
    pub high:f64, pub thin:f64, pub sheets:f64, pub speed:f64,
}
impl Sheets {
    pub const SOURCE: Self = Self {most:0.17,from:0.6,soft:0.16,bank_size:220.,wisp_size:36.,
        fine_size:12.,bank_share:0.6,wisp_share:0.6,low:0.2,high:7.5,thin:0.01,sheets:7.,speed:1.};
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Input {
    frame: [[f32; 4]; 8],
    pub token: u64,
    pub epoch: u32,
    pub count: u32,
}
impl Input {
    pub fn new(
        v: &crate::precipitation::View,
        amount: f64,
        sky: &crate::atmosphere::SourceSkyFrame,
        epoch: u32,
        token: u64,
        count: u32,
        tune: Volume,
    ) -> Result<Self> {
        ensure!(
            token > 0
                && count > 0
                && count <= 169
                && amount.is_finite()
                && (0. ..=1.).contains(&amount),
            "mist actual bank/frame"
        );
        let (projection, view) = v.camera.matrices(v.aspect);
        let p = projection.to_cols_array_2d();
        let mut frame = [[0.; 4]; 8];
        frame[..4].copy_from_slice(&view.to_cols_array_2d().map(|r| r.map(|n| n as f32)));
        frame[4] = [
            sky.atmosphere.haze[0] as f32,
            sky.atmosphere.haze[1] as f32,
            sky.atmosphere.haze[2] as f32,
            sky.lighting.exposure as f32,
        ];
        ensure!((0. ..=1.5).contains(&tune.density) && (0.05..=0.8).contains(&tune.edge)
            && (2. ..=30.).contains(&tune.noise_size) && (0. ..=3.).contains(&tune.speed)
            && (8. ..=16.).contains(&tune.steps), "mist volume controls");
        frame[5] = [tune.density as f32, tune.edge as f32, (1. / tune.noise_size) as f32, tune.speed as f32];
        frame[6] = [amount as f32, tune.steps.round() as f32, v.camera.near as f32, v.time as f32];
        frame[7] = [p[2][2] as f32, p[3][2] as f32, 0., 0.];
        ensure!(
            frame.iter().flatten().all(|n| n.is_finite()) && frame[4][3] != 0.,
            "mist finite actual camera/sky"
        );
        Ok(Self {
            frame,
            token,
            epoch,
            count,
        })
    }
}
struct Upload {
    vertices: Vec<Vertex>,
    map: Weak<MapIndex>,
    epoch: u32,
    token: u64,
    flushed: u64,
    slot: usize,
}
pub(crate) struct Ready {
    pub depth_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    vertices: [wgpu::Buffer; 2],
    indices: wgpu::Buffer,
    _noise: wgpu::Texture,
    upload: Mutex<Upload>,
    samples: u32,
}
#[cfg(not(target_arch="wasm32"))]
pub(crate) struct AaDepth {
    pub(crate) layout:wgpu::BindGroupLayout,
    pipeline:crate::antialiasing::Pipeline,
    samples:u32,
}
#[cfg(not(target_arch="wasm32"))]
pub(crate) const AA_CPU_BYTES:usize=std::mem::size_of::<AaDepth>()+crate::antialiasing::RECIPE_ALLOCATION_BYTES+4*(WGSL.len()+crate::street_lamps::WGSL.len()+256)+4*std::mem::size_of::<String>()+8*std::mem::size_of::<wgpu::BindGroupLayoutEntry>();
impl Ready{
    pub(crate) fn depth_layout_snapshot(&self)->wgpu::BindGroupLayout{self.depth_layout.clone()}
}
#[cfg(not(target_arch="wasm32"))]
impl Ready{
    pub(crate) fn aa_key(&self)->wgpu::RenderPipeline{self.pipeline.raw_clone()}
    pub(crate) fn prepare_quality_depth(&self,r:&Renderer,samples:u32,soft:bool)->Result<AaDepth>{
        DepthPreparation::new(self,r)?.prepare(samples,soft)
    }
    pub(crate) fn replace_aa_depth(&mut self,candidate:AaDepth)->AaDepth{AaDepth{layout:std::mem::replace(&mut self.depth_layout,candidate.layout),pipeline:std::mem::replace(&mut self.pipeline,candidate.pipeline),samples:std::mem::replace(&mut self.samples,candidate.samples)}}
}
#[cfg(not(target_arch="wasm32"))]
pub(crate) struct DepthPreparation {device:wgpu::Device,camera:wgpu::BindGroupLayout,frame:wgpu::BindGroupLayout,atmosphere:wgpu::BindGroupLayout,pipeline:crate::antialiasing::Pipeline,quality:crate::shadow_quality::Quality}
#[cfg(not(target_arch="wasm32"))]
impl DepthPreparation {
    pub(crate) fn new(current:&Ready,r:&Renderer)->Result<Self>{
        Ok(Self{device:r.device.clone(),camera:r.camera_layout.clone(),frame:current.pipeline.get_bind_group_layout(1),
            atmosphere:r.shared_atmosphere.as_ref().context("Source mist current atmosphere")?.layout.clone(),pipeline:current.pipeline.clone(),quality:r.shadow_quality()})
    }
    pub(crate) fn prepare(&self,samples:u32,soft:bool)->Result<AaDepth>{
        ensure!(matches!(samples,1|4),"Source mist AA samples");
        let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source AA stored opaque depth"),entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension:wgpu::TextureViewDimension::D2,multisampled:samples>1},count:None}]});
        let pipeline_layout=self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Source AA volume with retained frame/noise/geometry"),bind_group_layouts:&[Some(&self.camera),Some(&self.frame),Some(&layout),Some(&self.atmosphere)],immediate_size:0});
        let module=crate::portable_depth::create_with_quality(&self.device,wgpu::ShaderModuleDescriptor{label:Some("Source AA volume actual stored-depth variant"),source:wgpu::ShaderSource::Wgsl(shader(samples)?.into())},crate::shadow_quality::Quality{soft,..self.quality});
        let pipeline=self.pipeline.prepare_depth_variant(&self.device,samples,pipeline_layout,module,Some(soft))?;
        Ok(AaDepth{layout,pipeline,samples})
    }
}
pub(crate) fn depth_bind(device:&wgpu::Device,layout:&wgpu::BindGroupLayout,view:&wgpu::TextureView)->wgpu::BindGroup{
    device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source current target stored depth"),layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(view)}]})
}
pub fn shader(samples: u32) -> Result<String> {
    let source = WGSL.replace(
        "// DEPTH_DECL",
        if samples > 1 {
            "@group(2) @binding(0) var opaque_depth:texture_depth_multisampled_2d;"
        } else {
            "@group(2) @binding(0) var opaque_depth:texture_depth_2d;"
        },
    );
    ensure!(
        source.capacity() <= 2 * (WGSL.len() + 256),
        "mist finite private shader substitution"
    );
    let bytes = crate::street_lamps::WGSL.len() + source.len() + 1;
    let mut s = String::new();
    s.try_reserve_exact(bytes)?;
    ensure!(s.capacity() <= 2 * bytes, "mist bounded shader assembly");
    s.push_str(crate::street_lamps::WGSL);
    s.push(char::from(10));
    s.push_str(&source);
    Ok(s)
}
impl Ready {
    /// Called inside precipitation's paired device scopes, with no awaits.
    pub fn new(r: &Renderer, samples: u32) -> Result<Option<Self>> {
        let depth = r
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::Depth32Float);
        let noise = r
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::R8Unorm);
        if !depth
            .allowed_usages
            .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT)
            || !depth.flags.sample_count_supported(samples)
            || !noise
                .allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
            || !noise
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
            || r.device.limits().max_texture_dimension_3d < 32
            || r.device.limits().max_sampled_textures_per_shader_stage < 12
            || r.device.limits().max_samplers_per_shader_stage < 4
        {
            return Ok(None);
        }
        let atmosphere = r
            .shared_atmosphere
            .as_ref()
            .context("mist actual atmosphere")?;
        let data = local_mist::noise()?;
        let index = local_mist::indices()?;
        let source = shader(samples)?;
        let latest = local_mist::vertices()?;
        let uniform = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source local mist frame128"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lattice = r.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source seeded local mist lattice32"),
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        r.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &lattice,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(32),
                rows_per_image: Some(32),
            },
            wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 32,
            },
        );
        let view = lattice.create_view(&Default::default());
        let sampler = r.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source mist trilinear repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source mist private frame/noise"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(FRAME_BYTES),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D3,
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
                ],
            });
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source mist private frame/noise"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let depth_layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source stored opaque depth, detached during sampling"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                }],
            });
        let pl = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source local mist volume"),
                bind_group_layouts: &[
                    Some(&r.camera_layout),
                    Some(&layout),
                    Some(&depth_layout),
                    Some(&atmosphere.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source local volume depth/noise/lamp"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        },r.shadow_quality());
        const ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32];
        let pipeline = crate::antialiasing::create_depth_reader(&r.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source backface volume alpha, no depth attachment"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("volume_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 52,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRS,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("volume_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            });
        let vertices = std::array::from_fn(|_| {
            r.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source mist current/candidate vertices"),
                size: (local_mist::VERTICES * 52) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let indices = crate::buffer_upload::create(
            &r.device,
            "Source complete mist indices",
            bytemuck::cast_slice(&index),
            wgpu::BufferUsages::INDEX,
        )?;
        Ok(Some(Self {
            depth_layout,
            uniform,
            bind,
            pipeline,
            vertices,
            indices,
            _noise: lattice,
            upload: Mutex::new(Upload {
                vertices: latest,
                map: Weak::new(),
                epoch: 0,
                token: 0,
                flushed: 0,
                slot: 0,
            }),
            samples,
        }))
    }
    pub fn flush(&self, r: &Renderer, input: Input) -> Result<(u64, u64)> {
        let mut u = self.upload.lock().unwrap();
        ensure!(
            u.epoch == input.epoch
                && u.token == input.token
                && u.map.strong_count() > 0
                && u.vertices.len() == input.count as usize * 24,
            "mist frame/current bank ownership"
        );
        let mut bytes = FRAME_BYTES;
        let mut calls = 1;
        if u.flushed != u.token {
            u.slot ^= 1;
            r.queue
                .write_buffer(&self.vertices[u.slot], 0, bytemuck::cast_slice(&u.vertices));
            bytes += (u.vertices.len() * 52) as u64;
            calls += 1;
            u.flushed = u.token;
        }
        r.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&input.frame));
        Ok((bytes, calls))
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        input: Input,
        depth: &'a wgpu::BindGroup,
        atmosphere: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        let u = self.upload.lock().unwrap();
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, depth, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.set_vertex_buffer(0, self.vertices[u.slot].slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..input.count * 36, 0, 0..1);
        stats.local_mist_draws += 1;
        stats.local_mist_banks += u64::from(input.count);
        stats.triangles += u64::from(input.count) * 12;
    }
}
impl Renderer {
    pub fn local_mist_ready(&self) -> bool {
        self.precipitation
            .as_ref()
            .is_some_and(|p| p.volume.is_some())
    }
    pub fn local_mist_current(&self, epoch: u32, map: &Arc<MapIndex>, token: u64) -> bool {
        self.precipitation
            .as_ref()
            .and_then(|p| p.volume.as_ref())
            .is_some_and(|v| {
                let u = v.upload.lock().unwrap();
                u.epoch == epoch && u.token == token && u.map.ptr_eq(&Arc::downgrade(map))
            })
    }
    pub fn stage_local_mist(
        &self,
        epoch: u32,
        map: &Arc<MapIndex>,
        vertices: &[Vertex],
    ) -> Result<u64> {
        let p = self
            .precipitation
            .as_ref()
            .context("mist weather not prepared")?;
        p.check(self)?;
        let v = p
            .volume
            .as_ref()
            .context("sampled opaque depth unavailable; sheets fallback")?;
        ensure!(
            vertices.len() <= local_mist::VERTICES && vertices.len().is_multiple_of(24),
            "mist complete Source banks"
        );
        let mut u = v.upload.lock().unwrap();
        u.vertices.clear();
        u.vertices.extend_from_slice(vertices);
        u.epoch = epoch;
        u.map = Arc::downgrade(map);
        u.token = u.token.checked_add(1).context("mist token exhausted")?;
        Ok(u.token)
    }
    pub fn local_mist_status(&self) -> Status {
        if let Some(v) = self.precipitation.as_ref().and_then(|p| p.volume.as_ref()) {
            let u = v.upload.lock().unwrap();
            Status {
                sampled_depth_available: true,
                samples: v.samples,
                stored_depth_sample: 0,
                token: u.token,
                flushed: u.flushed,
                epoch: u.epoch,
                banks: u.vertices.len() / 24,
                current_owner: u.map.strong_count() > 0,
                gpu_allowance_bytes: GPU_ALLOWANCE_BYTES,
                cpu_allowance_bytes: CPU_BYTES,
            }
        } else {
            Status {
                gpu_allowance_bytes: GPU_ALLOWANCE_BYTES,
                cpu_allowance_bytes: CPU_BYTES,
                ..Status::default()
            }
        }
    }
}
