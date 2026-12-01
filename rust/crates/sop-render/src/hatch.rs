//! Fixed formed hatch: source compact motion/appearance and readiness-owned GPU data.
use anyhow::{Result, ensure};
use sop_world::models::HatchFittings;
use std::f64::consts::TAU;
pub const ROLL_CENTRE: f32 = 0.44;
#[derive(Clone, Copy, Debug)]
pub struct HatchAppearance {
    pub linear: [f32; 3],
    pub lamps: u32,
}
impl HatchAppearance {
    pub fn from_hex(hex: &str, lamps: u32) -> Result<Self> {
        ensure!(
            hex.len() == 7
                && hex.starts_with('#')
                && hex[1..].bytes().all(|c| c.is_ascii_hexdigit()),
            "hatch paint must be #rrggbb"
        );
        ensure!(lamps < 128, "hatch lamp bits exceed supported source flags");
        let mut linear = [0.; 3];
        for (i, v) in linear.iter_mut().enumerate() {
            let value = u8::from_str_radix(&hex[1 + i * 2..3 + i * 2], 16)? as f64 / 255.;
            *v = if value < 0.04045 {
                (value / 12.92) as f32
            } else {
                ((value + 0.055) / 1.055).powf(2.4) as f32
            };
        }
        Ok(Self { linear, lamps })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct HatchWheels {
    pub roll: [f32; 4],
    pub level: [f32; 4],
    pub shift: [f32; 4],
}
/// Source CarPool wheelTravel state. Updated once by the host render extraction;
/// never advances gameplay or reads a retired world/tile object.
#[derive(Clone, Copy)]
pub struct HatchMotion {
    position: [f64; 2],
    angle: f64,
    plate: u32,
    front: f64,
    rear: f64,
    track: f64,
    radius: f64,
}
fn js_round(v: f64) -> f64 {
    let floor = v.floor();
    if v - floor < 0.5 { floor } else { floor + 1. }
}
fn uint32(v: f64) -> u32 {
    v.rem_euclid(4294967296.) as u32
}
impl HatchMotion {
    pub fn new(fittings: &HatchFittings, position: [f64; 2]) -> Result<Self> {
        Self::from_mounts(&fittings.wheel_mounts, position)
    }
    /// Same source wheelTravel state for another actual model's authored mounts.
    pub fn from_mounts(mounts: &[f64; 16], position: [f64; 2]) -> Result<Self> {
        ensure!(
            position
                .iter()
                .all(|v| v.is_finite() && (v * 100.).is_finite())
                && (position[0] + position[1]).is_finite(),
            "invalid hatch motion origin"
        );
        let m = *mounts;
        let (front, rear, track, radius) = (m[0], m[8], 2. * m[2].abs(), m[1]);
        ensure!(
            [front, rear, track, radius].iter().all(|v| v.is_finite())
                && front > rear
                && track > 0.
                && radius > 0.,
            "invalid hatch axle fitting"
        );
        let hash = uint32(js_round(position[0] * 100.)).wrapping_mul(73856093)
            ^ uint32(js_round(position[1] * 100.)).wrapping_mul(19349663);
        Ok(Self {
            position,
            angle: (position[0] + position[1]) % TAU,
            plate: 100000 + hash % 900000,
            front,
            rear,
            track,
            radius,
        })
    }
    pub fn registration(&self) -> u32 {
        self.plate
    }
    pub fn update(
        &mut self,
        position: [f64; 2],
        heading: f64,
        steering: f64,
        travel: [f64; 4],
    ) -> Result<HatchWheels> {
        ensure!(
            position
                .iter()
                .chain([&heading, &steering])
                .chain(&travel)
                .all(|v| v.is_finite()),
            "invalid hatch motion input"
        );
        let distance = (position[0] - self.position[0]) * heading.cos()
            + (position[1] - self.position[1]) * heading.sin();
        let angle = (self.angle - distance / self.radius) % TAU;
        let [fl, fr, rl, rr] = travel;
        let pitch = (fl + fr - rl - rr) / 2. / (self.front - self.rear);
        let right = (fr + rr - fl - rl) / 2. / self.track;
        // Source Euler XYZ(-right,0,pitch), kept double precision until upload.
        let (sx, cx) = (-right / 2.).sin_cos();
        let (sz, cz) = (pitch / 2.).sin_cos();
        let level = [sx * cz, -sx * sz, cx * sz, cx * cz].map(|v| v as f32);
        let lift = (fl + fr + rl + rr) / 4. - pitch * (self.front + self.rear) / 2.;
        let twist = ((fl - fr - rl + rr) / 4.).clamp(-0.12, 0.12);
        let result = HatchWheels {
            roll: [
                angle.cos() as f32,
                angle.sin() as f32,
                (steering.sin() + 2. * js_round(twist / 0.0025)) as f32,
                -(self.plate as f32),
            ],
            level,
            shift: [0., lift as f32, 0., 0.],
        };
        ensure!(
            result
                .roll
                .iter()
                .chain(&result.level)
                .chain(&result.shift)
                .all(|v| v.is_finite()),
            "hatch wheel output overflow"
        );
        self.position = position;
        self.angle = angle;
        Ok(result)
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HatchPose {
    pub model: [[f32; 4]; 4],
    pub paint: [f32; 4],
    pub doors: [f32; 4],
    pub roll: [f32; 4],
    pub level: [f32; 4],
    pub shift: [f32; 4],
}
impl HatchPose {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.paint[3].is_finite()
                && self.paint[3].fract() == 0.
                && (0.0..128.).contains(&self.paint[3]),
            "invalid hatch lamp flags"
        );
        Self::new(
            self.model,
            HatchAppearance {
                linear: [self.paint[0], self.paint[1], self.paint[2]],
                lamps: self.paint[3] as u32,
            },
            self.doors,
            HatchWheels {
                roll: self.roll,
                level: self.level,
                shift: self.shift,
            },
        )?;
        ensure!(
            (100000.0..=999999.).contains(&-self.roll[3]) && self.roll[3].fract() == 0.,
            "invalid hatch registration"
        );
        let length = self.level.iter().map(|v| v * v).sum::<f32>();
        ensure!(
            (length - 1.).abs() < 0.001
                && (self.roll[0] * self.roll[0] + self.roll[1] * self.roll[1] - 1.).abs() < 0.001,
            "invalid hatch wheel rotation"
        );
        ensure!(
            self.shift[0] == 0. && self.shift[2] == 0. && self.shift[3] == 0.,
            "unsupported hatch shift components"
        );
        ensure!(
            (-97.0..=97.).contains(&self.roll[2]),
            "invalid hatch steering/travel packing"
        );
        Ok(())
    }
    pub fn new(
        model: [[f32; 4]; 4],
        appearance: HatchAppearance,
        doors: [f32; 4],
        wheels: HatchWheels,
    ) -> Result<Self> {
        ensure!(
            model.iter().flatten().all(|v| v.is_finite())
                && model[0][3] == 0.
                && model[1][3] == 0.
                && model[2][3] == 0.
                && model[3][3] == 1.,
            "invalid hatch affine matrix"
        );
        for a in 0..3 {
            for b in a..3 {
                let dot = model[a][0] * model[b][0]
                    + model[a][1] * model[b][1]
                    + model[a][2] * model[b][2];
                ensure!(
                    (dot - if a == b { 1. } else { 0. }).abs() < 0.001,
                    "hatch model matrix must be rigid"
                );
            }
        }
        ensure!(
            appearance
                .linear
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.).contains(v))
                && appearance.lamps < 128,
            "invalid hatch appearance"
        );
        ensure!(
            doors
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.1).contains(v)),
            "invalid hatch door angle"
        );
        ensure!(
            wheels
                .roll
                .iter()
                .chain(&wheels.level)
                .chain(&wheels.shift)
                .all(|v| v.is_finite()),
            "invalid hatch wheel state"
        );
        Ok(Self {
            model,
            paint: [
                appearance.linear[0],
                appearance.linear[1],
                appearance.linear[2],
                appearance.lamps as f32,
            ],
            doors,
            roll: wheels.roll,
            level: wheels.level,
            shift: wheels.shift,
        })
    }
}

use crate::{
    Renderer,
    diagnostics::DrawStats,
    tunnel_materials::{self, TextureChain},
};
use sop_world::models::{HatchSurface, Model, ModelIdentity, PreparedHatch};
use std::{ops::Range, sync::Arc};
use wgpu::util::DeviceExt;

/// Inactive, complete immutable resources. Dropping this leaves the active car
/// intact. Installation checks both renderer and immutable model ownership.
pub struct ReadyHatch {
    owner: ModelIdentity,
    renderer: Arc<()>,
    vertices: wgpu::Buffer,
    markers: wgpu::Buffer,
    indices: wgpu::Buffer,
    pose: wgpu::Buffer,
    _texture: wgpu::Texture,
    _sampler: wgpu::Sampler,
    bind: wgpu::BindGroup,
    pub(super) layout: wgpu::BindGroupLayout,
    pipelines: [wgpu::RenderPipeline; 2],
    opaque: Range<u32>,
    glazing: Range<u32>,
    texture_bytes: u64,
    /// Peak CPU mip payload during preparation; dropped before Ready returns.
    pub preparation_chain_bytes: u64,
}
impl ReadyHatch {
    pub(crate) fn registration_resources(&self) -> (&wgpu::Texture, &wgpu::Sampler, u64) {
        (&self._texture, &self._sampler, self.texture_bytes)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.size() + self.markers.size() + self.indices.size() + self.pose.size()
    }
    pub fn texture_bytes(&self) -> u64 {
        self.texture_bytes
    }
    /// Logical GPU payload, excluding opaque driver/pipeline overhead.
    pub fn retained_bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes()
    }
    pub fn owns(&self, model: &Model) -> bool {
        model.owns(&self.owner)
    }
    pub(super) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
    ) {
        self.draw_with(pass, glazing, stats, &self.pipelines[usize::from(glazing)]);
    }
    pub(super) fn draw_with<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        glazing: bool,
        stats: &mut DrawStats,
        pipeline: &'a wgpu::RenderPipeline,
    ) {
        let range = if glazing {
            self.glazing.clone()
        } else {
            self.opaque.clone()
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.markers.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        stats.triangles += u64::from(range.end - range.start) / 3;
        stats.actor_draws += 1;
        pass.draw_indexed(range, 0, 0..1);
    }
}
pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const BODY: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
    const MARKERS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![5=>Float32x3,6=>Float32];
    [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<sop_world::models::ActorVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &BODY,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<sop_world::models::HatchVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &MARKERS,
        },
    ]
}
pub fn registration_chain(max_dimension: u32) -> Result<TextureChain> {
    // Source Canvas2D output, not a replacement font rasterizer at game startup.
    let rgba = sop_world::unpack(include_bytes!("../assets/registration.rgba.gz"))?;
    TextureChain::from_rgba(512, 64, rgba, max_dimension)
}
pub fn registration_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source registration clamp/aniso4"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
impl Renderer {
    /// Complete preparation before application readiness/atomic model swap.
    /// No filesystem IO; every first-deploy resource is retained here.
    pub async fn prepare_hatch(&self, source: &PreparedHatch) -> Result<ReadyHatch> {
        source.validate()?;
        ensure!(
            source.draws.len() == 2
                && source.draws[0].surface == HatchSurface::Opaque
                && source.draws[1].surface == HatchSurface::Glazing,
            "unsupported hatch draw families"
        );
        tunnel_materials::validate_capabilities(
            self.adapter
                .get_texture_format_features(tunnel_materials::TEXTURE_FORMAT),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let limits = self.device.limits();
        ensure!(
            limits.max_vertex_buffers >= 2
                && limits.max_vertex_attributes >= 7
                && limits.max_vertex_buffer_array_stride >= 68
                && limits.max_uniform_buffer_binding_size >= 144
                && limits.max_bind_groups >= 2
                && limits.max_sampled_textures_per_shader_stage >= 1
                && limits.max_samplers_per_shader_stage >= 1,
            "hatch vertex/uniform limits unsupported"
        );
        let sizes = [
            source.model.vertices.len() * 68,
            source.markers.len() * 16,
            source.model.indices.len() * 4,
            144,
        ];
        ensure!(
            sizes
                .iter()
                .all(|&bytes| bytes > 0 && bytes as u64 <= limits.max_buffer_size)
                && sizes.iter().sum::<usize>() <= 64 * 1024 * 1024,
            "hatch GPU streams exceed device/preparation budget"
        );
        let chain = registration_chain(limits.max_texture_dimension_2d)?;
        let oom_scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("formed hatch material layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(144),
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
                ],
            });
        let upload = |label, contents, usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
        };
        let vertices = upload(
            "retained formed hatch vertices",
            bytemuck::cast_slice(&source.model.vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let markers = upload(
            "retained formed hatch markers",
            bytemuck::cast_slice(&source.markers),
            wgpu::BufferUsages::VERTEX,
        );
        let indices = upload(
            "retained formed hatch indices",
            bytemuck::cast_slice(&source.model.indices),
            wgpu::BufferUsages::INDEX,
        );
        let pose = upload(
            "retained formed hatch pose",
            &[0u8; 144],
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("source registration atlas"),
            size: wgpu::Extent3d {
                width: 512,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: chain.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: tunnel_materials::TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, mip) in chain.levels.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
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
        let view = texture.create_view(&Default::default());
        let sampler = self.device.create_sampler(&registration_sampler());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained formed hatch"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pose.as_entire_binding(),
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
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("formed hatch"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("hatch.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../../../shaders/hatch.wgsl").into(),
                ),
            });
        let pipelines = [false, true].map(|glazing| {
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(if glazing {
                        "source hatch glazing single pass"
                    } else {
                        "source hatch opaque"
                    }),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &vertex_layouts().map(Some),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(if glazing { "fs_glazing" } else { "fs_opaque" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
                            blend: glazing.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!glazing),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
        });
        // Guards are thread-local and !Send. Pop both in LIFO order before
        // awaiting either result, so native preparation can run in a Send task.
        let validation = scope.pop();
        let allocation = oom_scope.pop();
        let validation = validation.await;
        let allocation = allocation.await;
        if let Some(error) = validation.or(allocation) {
            anyhow::bail!("formed hatch GPU preparation: {error}");
        }
        Ok(ReadyHatch {
            owner: source.model.identity(),
            renderer: self.hatch_owner.clone(),
            vertices,
            markers,
            indices,
            pose,
            _texture: texture,
            _sampler: sampler,
            bind,
            layout,
            pipelines,
            opaque: source.draws[0].indices.clone(),
            glazing: source.draws[1].indices.clone(),
            texture_bytes: chain.bytes() as u64,
            preparation_chain_bytes: chain.bytes() as u64,
        })
    }
    pub fn install_hatch(
        &mut self,
        ready: ReadyHatch,
        model: &Model,
        initial: &HatchPose,
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            Arc::ptr_eq(&self.hatch_owner, &ready.renderer) && ready.owns(model),
            "hatch readiness owner mismatch"
        );
        ensure!(
            !self.actors.is_empty(),
            "foreground must be prepared before hatch activation"
        );
        initial.validate()?;
        self.queue
            .write_buffer(&ready.pose, 0, bytemuck::bytes_of(initial));
        // Fixed foreground car slot1 is replaced atomically, no double drawing.
        self.actors.truncate(1);
        self.hatch = Some(ready);
        self.original_hatch_cockpit = false;
        self.source_generation = generation;
        Ok(())
    }
    pub fn hatch_pose(&mut self, model: &Model, pose: &HatchPose) -> Result<()> {
        let hatch = self
            .hatch
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("formed hatch not active"))?;
        ensure!(hatch.owns(model), "hatch model owner mismatch");
        pose.validate()?;
        self.queue
            .write_buffer(&hatch.pose, 0, bytemuck::bytes_of(pose));
        if self.profiling {
            let mut upload = self.uploads.lock().unwrap();
            upload.0 += std::mem::size_of_val(pose) as u64;
            upload.1 += 1;
        }
        Ok(())
    }
    pub fn hatch_active(&self) -> bool {
        self.hatch.is_some()
    }
    pub fn retained_hatch_buffer_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::buffer_bytes)
    }
    pub fn retained_hatch_texture_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::texture_bytes)
    }
    pub fn retained_hatch_bytes(&self) -> u64 {
        self.hatch.as_ref().map_or(0, ReadyHatch::retained_bytes)
    }
}
