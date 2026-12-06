//! Authored Source close ironwork, receiver-only and outside MIRROR_LAYER.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
pub mod assets;
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
pub use sop_world::street_ironwork::LIMIT;
use std::{
    mem::size_of,
    sync::{Arc, Mutex},
    time::Duration,
};
use wgpu::util::DeviceExt;
pub type Model = [[f32; 4]; 4];
pub type Models = [[Model; LIMIT]; 4];
pub const FRAME_BYTES: u64 = 48;
pub const POSE_BYTES: usize = 4 * LIMIT * 64;
pub const GPU_RETAINED: u64 = assets::GPU_BYTES
    + sop_world::street_ironwork::GEOMETRY_BYTES as u64
    + 2 * POSE_BYTES as u64
    + FRAME_BYTES;
/// Both ordered image mip commands own their noFlip16 buffer until ACK.
pub const MIP_TEMPORARY_BYTES: usize = 2 * crate::building_plaster_mips::NO_FLIP_BYTES as usize;
pub const GPU_ALLOWANCE: usize = 2 * GPU_RETAINED as usize
    + assets::BASE_BYTES
    + sop_world::street_ironwork::GEOMETRY_BYTES
    + POSE_BYTES
    + FRAME_BYTES as usize
    + MIP_TEMPORARY_BYTES;
const _: () = assert!(GPU_RETAINED == 4_588_164 && GPU_ALLOWANCE == 12_616_288);
pub const CPU_RETAINED_BYTES: usize = size_of::<Ready>();
pub const CPU_RENDER_BYTES: usize = size_of::<sop_world::street_ironwork::Geometry>()
    + size_of::<Frame>()
    + size_of::<Ready>()
    + 3 * (include_str!("ironwork.wgsl").len()
        + include_str!("../../../../shaders/avatar.wgsl").len()
        + 32 * 1024)
    + 4 * size_of::<wgpu::BindGroup>();
struct Frame {
    models: Models,
    counts: [u32; 4],
    dirty: bool,
    slot: usize,
    wet: f32,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    scene: Arc<()>,
    samples: u32,
    pipeline: crate::antialiasing::Pipeline,
    layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    textures: [wgpu::Texture; 2],
    frame: Mutex<Frame>,
    ranges: [[u32; 2]; 4],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub counts: [u32; 4],
    pub rows: usize,
    pub image_sizes: [[u32; 2]; 2],
    pub gpu_bytes: u64,
    pub pending: bool,
    pub receiver_only: bool,
    pub mirrored: bool,
}
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s
        .find("struct Camera")
        .context("ironwork actual shared light prefix")?;
    let normal = include_str!("../../../../shaders/avatar.wgsl");
    let a = normal
        .find("fn tangent_normal(")
        .context("ironwork shared tangent frame")?;
    let b = normal
        .find("fn standard_light(")
        .context("ironwork shared Standard helpers")?;
    Ok(format!(
        "{}\n{}\n{}",
        &s[..at],
        &normal[a..b],
        include_str!("ironwork.wgsl")
    ))
}
impl Ready {
    fn check(&self, r: &Renderer) -> Result<()> {
        let scene = r
            .source_scene
            .as_ref()
            .context("ironwork actual Source scene")?;
        let sky = r
            .shared_atmosphere
            .as_ref()
            .context("ironwork actual atmosphere")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.shared, &sky.token)
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "ironwork current scene/lighting/sample owner"
        );
        Ok(())
    }
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> wgpu::BindGroup {
        make_bind(
            d,
            &self.layout,
            &self.uniform,
            &self.textures,
            &crate::texture_filtering::clamp(d, q, 4),
        )
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        let f = self.frame.lock().unwrap();
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for k in 0..4 {
            let n = f.counts[k];
            if n == 0 {
                continue;
            }
            let start = (f.slot * POSE_BYTES + k * LIMIT * 64) as u64;
            pass.set_vertex_buffer(1, self.poses.slice(start..start + (LIMIT * 64) as u64));
            pass.draw_indexed(self.ranges[k][0]..self.ranges[k][1], 0, 0..n);
            stats.ironwork_draws += 1;
            stats.ironwork_instances += u64::from(n);
            stats.triangles += u64::from(n) * u64::from(self.ranges[k][1] - self.ranges[k][0]) / 3;
        }
    }
    fn gpu_bytes(&self) -> u64 {
        self.vertices.size()
            + self.indices.size()
            + self.poses.size()
            + self.uniform.size()
            + self
                .textures
                .iter()
                .map(crate::texture_resolution::rgba_texture_bytes)
                .sum::<u64>()
    }
}
fn make_bind(
    d: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    textures: &[wgpu::Texture; 2],
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let views = textures
        .each_ref()
        .map(|t| t.create_view(&Default::default()));
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Source photographed ironwork"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&views[0]),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&views[1]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
impl Renderer {
    pub async fn prepare_street_ironwork(&mut self, pixels: &assets::Prepared) -> Result<()> {
        ensure!(
            self.street_ironwork.is_none(),
            "ironwork kit already installed"
        );
        let scene = self
            .source_scene
            .as_ref()
            .context("ironwork actual Source scene")?;
        self.check_source_owner(scene)?;
        let sky = self
            .shared_atmosphere
            .as_ref()
            .context("ironwork actual atmosphere")?;
        let samples = scene.sample_count();
        let l = self.device.limits();
        ensure!(
            l.max_vertex_attributes >= 7
                && l.max_vertex_buffers >= 2
                && l.max_inter_stage_shader_variables >= 4
                && l.max_bind_groups >= 4
                && l.max_texture_dimension_2d >= 768,
            "ironwork actual device limits"
        );
        for format in [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ] {
            crate::building_plaster_mips::validate_format(
                self.adapter.get_texture_format_features(format),
                self.adapter.get_downlevel_capabilities().flags,
            )?;
        }
        let base = self.picture(pixels.pixels(0), [768, 768], true)?;
        let normal = self.picture(pixels.pixels(1), [512, 512], true)?;
        let geometry = sop_world::street_ironwork::geometry();
        let code = shader()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let textures = [
            base.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb),
            normal.prepare_mips(wgpu::TextureFormat::Rgba8Unorm),
        ];
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("four complete Source casting templates"),
                contents: bytemuck::cast_slice(&geometry.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("authentic indexed ironwork topology"),
                contents: bytemuck::cast_slice(&geometry.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ironwork current/candidate four-kind matrices"),
            size: (2 * POSE_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ironwork48 actual camera/wetness"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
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
                label: Some("Source ironwork photographs and existing frame"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(FRAME_BYTES),
                        },
                        count: None,
                    },
                    texture(1),
                    texture(2),
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let sampler = crate::texture_filtering::clamp(&self.device, self.texture_filtering(), 4);
        let bind = make_bind(&self.device, &layout, &uniform, &textures, &sampler);
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ironwork unused group2"),
                entries: &[],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ironwork shared camera/Source atmosphere"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&sky.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(
            &self.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Source cast iron Standard actual photographs/normal"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let a = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
        let b = wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
        let pipeline = crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source close ironwork receiver only"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: 32,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &a,
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: 64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &b,
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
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
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            });
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "actual Source ironwork upload",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        ack?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "ironwork GPU preparation {validation:?} {oom:?}"
        );
        let ready = Ready {
            owner: self.lighting_owner.clone(),
            shared: sky.token.clone(),
            scene: scene.city_token().clone(),
            samples,
            pipeline,
            layout,
            bind,
            uniform,
            vertices,
            indices,
            poses,
            textures,
            frame: Mutex::new(Frame {
                models: [[[[0.; 4]; 4]; LIMIT]; 4],
                counts: [0; 4],
                dirty: false,
                slot: 0,
                wet: 0.,
            }),
            ranges: geometry.ranges,
        };
        ensure!(
            ready.gpu_bytes() <= GPU_RETAINED,
            "ironwork actual retained allocation exceeds prepaid full bank"
        );
        self.street_ironwork = Some(ready);
        Ok(())
    }
    pub fn stage_street_ironwork(&self, models: &Models, counts: [u32; 4], wet: f64) -> Result<()> {
        let bank = self
            .street_ironwork
            .as_ref()
            .context("Source ironwork kit pending")?;
        bank.check(self)?;
        ensure!(
            counts
                .iter()
                .try_fold(0u32, |n, v| n.checked_add(*v))
                .is_some_and(|n| n <= LIMIT as u32)
                && wet.is_finite()
                && (0. ..=1.).contains(&wet),
            "Source ironwork complete picture bound"
        );
        for (k, &n) in counts.iter().enumerate() {
            ensure!(
                models[k][..n as usize]
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| v.is_finite()),
                "Source ironwork finite accepted matrices"
            );
        }
        let mut frame = bank.frame.lock().unwrap();
        if frame.counts != counts || frame.models != *models {
            frame.models = *models;
            frame.counts = counts;
            frame.dirty = true;
        }
        frame.wet = wet as f32;
        Ok(())
    }
    pub fn clear_street_ironwork(&self) {
        if let Some(b) = &self.street_ironwork {
            let mut f = b.frame.lock().unwrap();
            f.counts = [0; 4];
            f.dirty = false;
        }
    }
    pub fn street_ironwork_ready(&self) -> bool {
        self.street_ironwork
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    pub fn street_ironwork_status(&self) -> Option<Status> {
        let b = self.street_ironwork.as_ref()?;
        let f = b.frame.lock().unwrap();
        Some(Status {
            counts: f.counts,
            rows: f.counts.iter().map(|&v| v as usize).sum(),
            image_sizes: b.textures.each_ref().map(|t| [t.width(), t.height()]),
            gpu_bytes: b.gpu_bytes(),
            pending: f.dirty,
            receiver_only: true,
            mirrored: false,
        })
    }
    pub(crate) fn flush_street_ironwork(&self, camera: &CameraUniform) -> Result<(u64, u64)> {
        let Some(b) = &self.street_ironwork else {
            return Ok((0, 0));
        };
        b.check(self)?;
        let mut f = b.frame.lock().unwrap();
        let mut bytes = FRAME_BYTES;
        let mut calls = 1;
        if f.dirty {
            f.slot ^= 1;
            for k in 0..4 {
                let n = f.counts[k] as usize;
                if n > 0 {
                    self.queue.write_buffer(
                        &b.poses,
                        (f.slot * POSE_BYTES + k * LIMIT * 64) as u64,
                        bytemuck::cast_slice(&f.models[k][..n]),
                    );
                    bytes += (n * 64) as u64;
                    calls += 1;
                }
            }
            f.dirty = false;
        }
        let values = [camera.eye, [f.wet, 0., 0., 0.], [0.; 4]];
        let mut values = values;
        values[0][3] = f.wet;
        self.queue
            .write_buffer(&b.uniform, 0, bytemuck::cast_slice(&values));
        Ok((bytes, calls))
    }
    pub(crate) fn retained_ironwork_buffer_bytes(&self) -> u64 {
        self.street_ironwork.as_ref().map_or(0, |b| {
            b.vertices.size() + b.indices.size() + b.poses.size() + b.uniform.size()
        })
    }
    pub(crate) fn retained_ironwork_texture_bytes(&self) -> u64 {
        self.street_ironwork.as_ref().map_or(0, |b| {
            b.textures
                .iter()
                .map(crate::texture_resolution::rgba_texture_bytes)
                .sum()
        })
    }
}
