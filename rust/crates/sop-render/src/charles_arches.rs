//! One immutable arches bank, sampled independently by every real pass camera.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    charles_arches::{ATLAS_SIZE, Part, Prepared, Vertex},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
    time::Duration,
};
pub const GPU_ALLOWANCE_BYTES: u64 = 32 * 1024 * 1024;
pub const PREPARATION_CPU_BYTES: usize = 48 * 1024 * 1024;
pub const CPU_ALLOWANCE_BYTES: usize = 16 * 1024;
pub struct Ready {
    source: Weak<Prepared>,
    asset: ModelIdentity,
    owner: Arc<()>,
    atmosphere: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    texture: wgpu::Texture,
    material: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipelines: [crate::sun_shadows::Pipeline; 2],
    parts: [Part; 4],
}
// Current recipe headers are paid by the Native cold AA envelope. The
// returned candidate's extra header is additionally inside PREPARATION_CPU_BYTES.
#[cfg(not(target_arch="wasm32"))]
const AA_HEADER_BYTES:usize=<Ready as crate::antialiasing::visit::Visit>::STATIC_SLOTS*crate::antialiasing::PIPELINE_CPU_DELTA;
#[cfg(not(target_arch="wasm32"))]
const AA_RECIPE_BYTES:usize=<Ready as crate::antialiasing::visit::Visit>::STATIC_SLOTS*crate::antialiasing::PIPELINE_RECIPE_CPU_BYTES;
#[cfg(target_arch="wasm32")]
const AA_HEADER_BYTES:usize=0;
#[cfg(target_arch="wasm32")]
const AA_RECIPE_BYTES:usize=0;
const _:()=assert!(2*(size_of::<Ready>()-AA_HEADER_BYTES+4096)+143*16<=CPU_ALLOWANCE_BYTES);
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub groups: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
}
pub fn shader() -> Result<String> {
    let full = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let prefix = &full[..full
        .find("struct Camera")
        .context("Charles shared Standard prefix")?];
    let stop = include_str!("../../../shaders/stop_signs.wgsl");
    let ggx = &stop[stop.find("fn ggx_brdf").context("shared Standard GGX")?
        ..stop
            .find("fn stop_lambert")
            .context("shared Standard end")?];
    let standard=crate::stop_signs::shader::standard_body().replace("let rough=material.control.x;","let dx=abs(dpdx(n));let dy=abs(dpdy(n));let d=max(dx,dy);let rough=min(1.,material.control.x+max(d.x,max(d.y,d.z)));");
    let standard = standard.replace(
        "let radiance=light.radiance.xyz*source_cloud(w);",
        "let radiance=light.radiance.xyz*source_cloud(w)*source_sun_visibility(w,n);",
    );
    Ok(format!(
        "{prefix}\n{}",
        include_str!("../../../shaders/charles_arches.wgsl")
            .replace("GGX_BODY", ggx)
            .replace("STANDARD_BODY", &standard)
    ))
}
fn visible(bounds: [[f32; 3]; 2], matrix: [[f32; 4]; 4]) -> bool {
    sop_world::chunks::Chunk {
        vertices: Vec::new(),
        indices: Vec::new(),
        bounds,
        double_sided: true,
        visibility: Default::default(),
        material: Default::default(),
        role: Default::default(),
    }
    .visible(matrix)
}
impl Ready {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        let source = self
            .source
            .upgrade()
            .context("Charles CPU asset owner retired")?;
        let shared = r
            .shared_atmosphere
            .as_ref()
            .context("Charles shared atmosphere")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.atmosphere, &shared.token)
                && source.same_asset(&self.asset)
                && r.source_scene
                    .as_ref()
                    .is_some_and(|s| s.sample_count() == self.samples),
            "Charles renderer/asset/sample lifetime"
        );
        r.device_loss.check_owner(&self.owner)?;
        Ok(())
    }
    pub fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + 4096
    }
    pub fn gpu_bytes(&self) -> u64 {
        let extent = self.texture.size();
        let (w, h) = (extent.width, extent.height);
        self.vertices.size()
            + self.indices.size()
            + self.material.size()
            + (0..12)
                .map(|m| u64::from((w >> m).max(1)) * u64::from((h >> m).max(1)) * 4)
                .sum::<u64>()
    }
    /// No camera buffer writes or remembered main-camera culling in this bank.
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        atmosphere: &'a wgpu::BindGroup,
        matrix: [[f32; 4]; 4],
        samples: u32,
        stats: &mut DrawStats,
    ) {
        let at = usize::from(samples == 1 && self.samples != 1);
        debug_assert!(samples == 1 || samples == self.samples);
        pass.set_pipeline(&self.pipelines[at]);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for p in &self.parts {
            if visible(p.bounds, matrix) {
                pass.draw_indexed(p.first..p.first + p.count, 0, 0..1);
                stats.charles_arch_draws += 1;
                stats.charles_arch_triangles += u64::from(p.count / 3);
                stats.triangles += u64::from(p.count / 3);
            } else {
                stats.charles_arch_culled += 1;
            }
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        atmosphere: &'a wgpu::BindGroup,
        matrix: [[f32; 4]; 4],
        stats: &mut DrawStats,
    ) {
        pass.set_pipeline(self.pipelines[0].depth_ref());
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for p in &self.parts {
            if visible(p.bounds, matrix) {
                pass.draw_indexed(p.first..p.first + p.count, 0, 0..1);
                stats.sun_shadow_landmark_draws += 1;
                stats.sun_shadow_triangles += u64::from(p.count / 3);
            }
        }
    }
}
impl Renderer {
    pub fn charles_arches_status(&self) -> Option<Status> {
        self.charles_arches.as_ref().map(|s| Status {
            ready: s.check(self).is_ok(),
            groups: 4,
            vertices: 20079,
            triangles: 11081,
            gpu_bytes: s.gpu_bytes(),
            cpu_bytes: s.cpu_bytes(),
        })
    }
    pub fn charles_arches_ready(&self, source: &Prepared) -> bool {
        self.charles_arches
            .as_ref()
            .is_some_and(|s| source.same_asset(&s.asset) && s.check(self).is_ok())
    }
    pub fn retire_charles_arches(&mut self) {
        self.charles_arches = None;
        if let Some(shared)=&self.shared_atmosphere{*shared.sun_shadows.last.lock().unwrap()=None;}
    }
    pub async fn prepare_charles_arches(&self, source: &Arc<Prepared>) -> Result<Ready> {
        let scene = self
            .source_scene
            .as_ref()
            .context("Charles actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "Charles actual atmosphere profile"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("Charles atmosphere")?;
        let samples = scene.sample_count();
        let code = shader()?;
        ensure!(
            code.len() <= 1024 * 1024,
            "Charles bounded shader preparation"
        );
        let texture_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(texture_format),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let reader = image::ImageReader::with_format(
            std::io::Cursor::new(&source.jpeg),
            image::ImageFormat::Jpeg,
        );
        let size = reader.into_dimensions()?;
        ensure!(
            [size.0, size.1] == ATLAS_SIZE
                && size.0 <= self.device.limits().max_texture_dimension_2d,
            "Charles actual atlas dimensions"
        );
        let rgba_bytes = u64::from(size.0) * u64::from(size.1) * 4;
        let gpu_bytes = source.gpu_bytes() as u64 + 16;
        let old = self.charles_arches.as_ref().map_or(0, Ready::gpu_bytes);
        ensure!(
            old + gpu_bytes + rgba_bytes + 4 <= GPU_ALLOWANCE_BYTES,
            "Charles old/new/mip/Queue GPU ownership"
        );
        let mut reader = image::ImageReader::with_format(
            std::io::Cursor::new(&source.jpeg),
            image::ImageFormat::Jpeg,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(size.0);
        limits.max_image_height = Some(size.1);
        limits.max_alloc = Some(4 * rgba_bytes);
        reader.limits(limits);
        let pixels = reader.decode()?.into_rgba8();
        ensure!(
            pixels.len() == rgba_bytes as usize
                && 4 * rgba_bytes as usize + pixels.len() + 2 * code.len() + CPU_ALLOWANCE_BYTES + 2 * AA_RECIPE_BYTES
                    <= PREPARATION_CPU_BYTES,
            "Charles bounded actual CPU upload"
        );
        self.poll_device_loss()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = (|| -> Result<_> {
            let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                    label: Some("Source Charles sandstone Standard"),
                    source: wgpu::ShaderSource::Wgsl(code.into()),
                },self.shadow_quality());
            let layout = self
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Charles original JPEG material"),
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
                    ],
                });
            let empty_layout =
                self.device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("Charles unused group"),
                        entries: &[],
                    });
            let pipeline_layout =
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("Charles real pass camera/lighting"),
                        bind_group_layouts: &[
                            Some(&self.camera_layout),
                            Some(&layout),
                            Some(&empty_layout),
                            Some(&shared.layout),
                        ],
                        immediate_size: 0,
                    });
            let vertices = crate::buffer_upload::create(
                &self.device,
                "Charles all4 original vault groups",
                bytemuck::cast_slice(&source.vertices),
                wgpu::BufferUsages::VERTEX,
            )?;
            let indices = crate::buffer_upload::create(
                &self.device,
                "Charles actual indices",
                bytemuck::cast_slice(&source.indices),
                wgpu::BufferUsages::INDEX,
            )?;
            let material = crate::buffer_upload::create(
                &self.device,
                "Charles genuine sandstone roughness",
                bytemuck::cast_slice(&[source.roughness, 0f32, 0., 0.]),
                wgpu::BufferUsages::UNIFORM,
            )?;
            let texture = crate::native_asphalt::image::prepare_image(
                &self.device,
                &self.queue,
                &pixels,
                size.0,
                size.1,
                texture_format,
                4,
            );
            let view = texture.create_view(&Default::default());
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("glTF default repeat trilinear"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Charles sandstone"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: material.as_entire_binding(),
                    },
                ],
            });
            let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Charles empty"),
                layout: &empty_layout,
                entries: &[],
            });
            let attrs =
                wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4];
            let pipeline = |count| {
                crate::sun_shadows::Pipeline::new(
                    &self.device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("Charles double side Standard and sun depth"),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_arch"),
                            compilation_options: Default::default(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: size_of::<Vertex>() as u64,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &attrs,
                            })],
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_arch"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: SCENE_FORMAT,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        primitive: wgpu::PrimitiveState {
                            cull_mode: None,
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
            let pipelines = [pipeline(samples), pipeline(1).fixed_samples()];
            Ok(Ready {
                source: Arc::downgrade(source),
                asset: source.identity(),
                owner: self.lighting_owner.clone(),
                atmosphere: shared.token.clone(),
                samples,
                vertices,
                indices,
                texture,
                material,
                bind,
                empty,
                pipelines,
                parts: source.parts,
            })
        })();
        // Pop both in LIFO even if a mapped upload failed inside the closure.
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        let polled = self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        });
        let validation = validation.await;
        let oom = oom.await;
        polled?;
        self.poll_device_loss()?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Charles GPU prepare {validation:?} {oom:?}"
        );
        result
    }
    pub fn install_charles_arches(&mut self, ready: Ready, source: &Prepared) -> Result<()> {
        ready.check(self)?;
        ensure!(
            source.same_asset(&ready.asset),
            "Charles install actual source"
        );
        self.charles_arches = Some(ready);
        if let Some(shared)=&self.shared_atmosphere{*shared.sun_shadows.last.lock().unwrap()=None;}
        Ok(())
    }
}
