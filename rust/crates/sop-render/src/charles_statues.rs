//! Authentic deck-owned Source statues and bronze, sampled by each real pass camera.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    charles_arches::Vertex,
    charles_statues::{Group, Prepared},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const GPU_ALLOWANCE_BYTES: u64 = 32 * 1024 * 1024;
pub const PREPARATION_CPU_BYTES: usize = 32 * 1024 * 1024;
pub const CPU_ALLOWANCE_BYTES: usize = sop_world::models::charles_statues::STATIC_CPU_BYTES;
/// One actual pass's immutable camera and Source tile-selection snapshot.
pub(crate) struct Pass<'a> {
    pub camera: &'a wgpu::BindGroup,
    pub atmosphere: &'a wgpu::BindGroup,
    pub matrix: [[f32; 4]; 4],
    pub samples: u32,
    pub mask: u64,
    pub detail: bool,
}
pub struct Ready {
    source: Weak<Prepared>,
    asset: ModelIdentity,
    owner: Arc<()>,
    atmosphere: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    textures: [wgpu::Texture; 2],
    materials: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    empty: wgpu::BindGroup,
    pipelines: [[crate::sun_shadows::Pipeline; 2]; 2],
    groups: Vec<Group>,
}
const _: () = assert!(
    2 * (size_of::<Ready>() + 4096)
        + 64 * (size_of::<Group>() + size_of::<sop_world::models::charles_statues::Witness>())
        + 49 * 64
        + 4096
        <= 64 * 1024
);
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
        .context("Charles statues shared Standard prefix")?];
    let stop = include_str!("../../../shaders/stop_signs.wgsl");
    let ggx = &stop[stop.find("fn ggx_brdf").context("shared Standard GGX")?
        ..stop
            .find("fn stop_lambert")
            .context("shared Standard end")?];
    let standard=crate::stop_signs::shader::standard_body().replace("let metallic=material.control.y;","let metallic=metalness;").replace("let rough=material.control.x;","let dx=abs(dpdx(n));let dy=abs(dpdy(n));let d=max(dx,dy);let rough=min(1.,max(.0525,roughness)+max(d.x,max(d.y,d.z)));");
    let standard = standard.replace("source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms);","source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms)+diffuse*source_lamp_light(w,n,false)*(1.-material.control.z);").replace(
        "let radiance=light.radiance.xyz*source_cloud(w);",
        "let radiance=light.radiance.xyz*source_cloud(w)*source_sun_visibility(w,n);",
    );
    Ok(format!(
        "diagnostic(off, derivative_uniformity);\n{prefix}\n{}",
        include_str!("../../../shaders/charles_statues.wgsl")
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
            .context("Charles statues CPU asset owner retired")?;
        let shared = r
            .shared_atmosphere
            .as_ref()
            .context("Charles statues shared atmosphere")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.atmosphere, &shared.token)
                && source.same_asset(&self.asset)
                && r.source_scene
                    .as_ref()
                    .is_some_and(|s| s.sample_count() == self.samples),
            "Charles statues renderer/asset/sample lifetime"
        );
        r.device_loss.check_owner(&self.owner)?;
        Ok(())
    }
    pub(crate) fn upload_cut(&self, queue: &wgpu::Queue, cut: [f32; 4]) {
        queue.write_buffer(&self.materials[0], 16, bytemuck::cast_slice(&cut));
    }
    pub fn cpu_bytes(&self) -> usize {
        size_of::<Self>() + 4096 + self.groups.capacity() * size_of::<Group>()
    }
    pub fn gpu_bytes(&self) -> u64 {
        self.vertices.size()
            + self.indices.size()
            + 64
            + self
                .textures
                .iter()
                .map(|t| {
                    let s = t.size();
                    (0..t.mip_level_count())
                        .map(|m| {
                            u64::from((s.width >> m).max(1)) * u64::from((s.height >> m).max(1)) * 4
                        })
                        .sum::<u64>()
                })
                .sum::<u64>()
    }
    /// No camera buffer writes or remembered main-camera culling in this bank.
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        input: Pass<'a>,
        stats: &mut DrawStats,
    ) {
        let Pass {
            camera,
            atmosphere,
            matrix,
            samples,
            mask,
            detail,
        } = input;
        let at = usize::from(samples == 1 && self.samples != 1);
        debug_assert!(samples == 1 || samples == self.samples);
        pass.set_pipeline(&self.pipelines[0][at]);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.binds[0], &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (i, g) in self.groups.iter().enumerate() {
            if mask & (1u64 << i) == 0 || (g.kind == 1 && detail) || (g.kind == 2 && !detail) {
                continue;
            }
            let p = &g.part;
            pass.set_pipeline(&self.pipelines[usize::from(g.kind == 2)][at]);
            pass.set_bind_group(1, &self.binds[usize::from(g.kind == 2)], &[]);
            if visible(p.bounds, matrix) {
                pass.draw_indexed(p.first..p.first + p.count, 0, 0..1);
                stats.charles_statue_draws += 1;
                if g.kind == 2 {
                    stats.charles_nepomuk_draws += 1;
                } else if g.kind == 1 {
                    stats.charles_nepomuk_fallback_draws += 1;
                } else if g.kind == 3 {
                    stats.charles_cutwater_draws += 1;
                }
                stats.charles_statue_triangles += u64::from(p.count / 3);
                stats.triangles += u64::from(p.count / 3);
            } else {
                stats.charles_statue_culled += 1;
            }
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        atmosphere: &'a wgpu::BindGroup,
        matrix: [[f32; 4]; 4],
        mask: u64,
        detail: bool,
        stats: &mut DrawStats,
    ) {
        pass.set_pipeline(self.pipelines[0][0].depth_ref());
        pass.set_bind_group(1, &self.binds[0], &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (i, g) in self.groups.iter().enumerate() {
            if mask & (1u64 << i) == 0 || (g.kind == 1 && detail) || (g.kind == 2 && !detail) {
                continue;
            }
            let p = &g.part;
            pass.set_bind_group(1, &self.binds[usize::from(g.kind == 2)], &[]);
            if visible(p.bounds, matrix) {
                pass.draw_indexed(p.first..p.first + p.count, 0, 0..1);
                stats.sun_shadow_landmark_draws += 1;
                stats.sun_shadow_triangles += u64::from(p.count / 3);
            }
        }
    }
}
impl Renderer {
    pub fn charles_statues_status(&self) -> Option<Status> {
        self.charles_statues.as_ref().map(|s| Status {
            ready: s.check(self).is_ok(),
            groups: s.groups.len(),
            vertices: s.vertices.size() as usize / size_of::<Vertex>(),
            triangles: s.indices.size() as usize / 12,
            gpu_bytes: s.gpu_bytes(),
            cpu_bytes: s.cpu_bytes(),
        })
    }
    pub fn charles_statues_ready(&self, source: &Prepared) -> bool {
        self.charles_statues
            .as_ref()
            .is_some_and(|s| source.same_asset(&s.asset) && s.check(self).is_ok())
    }
    pub fn retire_charles_statues(&mut self) {
        self.charles_statues = None;
        if let Some(shared) = &self.shared_atmosphere {
            *shared.sun_shadows.last.lock().unwrap() = None;
        }
    }
    pub async fn prepare_charles_statues(&self, source: &Arc<Prepared>) -> Result<Ready> {
        self.prepare_charles_statues_with_programs(source, None).await
    }
    pub async fn prepare_charles_statues_with_programs(&self, source: &Arc<Prepared>, programs: Option<&crate::charles_programs::Programs>) -> Result<Ready> {
        self.prepare_charles_statues_upload(source, programs, None).await
    }
    pub async fn prepare_charles_statues_upload(
        &self, source: &Arc<Prepared>,
        programs: Option<&crate::charles_programs::Programs>,
        credit: Option<crate::charles_programs::UploadCredit>,
    ) -> Result<Ready> {
        let scene = self
            .source_scene
            .as_ref()
            .context("Charles statues actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "Charles statues actual atmosphere profile"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("Charles statues atmosphere")?;
        let samples = scene.sample_count();
        let code = shader()?;
        ensure!(
            code.len() <= 1024 * 1024,
            "Charles statues bounded shader preparation"
        );
        let texture_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(texture_format),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let encoded = source
            .bronze
            .as_ref()
            .map(|b| [b.jpeg.as_slice(), b.metal.as_slice()]);
        let sizes = if encoded.is_some() {
            [[1024u32, 1024], [256, 256]]
        } else {
            [[1, 1], [1, 1]]
        };
        let formats = [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ];
        let mut pixels = [Vec::new(), Vec::new()];
        for i in 0..2 {
            if let Some(images) = encoded {
                let format = if i == 0 {
                    image::ImageFormat::Jpeg
                } else {
                    image::ImageFormat::Png
                };
                let size = image::ImageReader::with_format(std::io::Cursor::new(images[i]), format)
                    .into_dimensions()?;
                ensure!(
                    [size.0, size.1] == sizes[i]
                        && size.0 <= self.device.limits().max_texture_dimension_2d,
                    "Nepomuk genuine texture dimensions"
                );
                let mut reader =
                    image::ImageReader::with_format(std::io::Cursor::new(images[i]), format);
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(size.0);
                limits.max_image_height = Some(size.1);
                limits.max_alloc = Some(4 * u64::from(size.0) * u64::from(size.1) * 4);
                reader.limits(limits);
                pixels[i] = reader.decode()?.into_rgba8().into_raw();
            } else {
                pixels[i] = vec![255; 4];
            }
        }
        let rgba_bytes = pixels.iter().map(Vec::len).sum::<usize>();
        let old = self.charles_statues.as_ref().map_or(0, Ready::gpu_bytes);
        ensure!(
            old + source.gpu_bytes() as u64 + rgba_bytes as u64 + 64 <= GPU_ALLOWANCE_BYTES,
            "Charles statues old/new/two-texture Queue bound"
        );
        ensure!(
            4 * rgba_bytes + rgba_bytes + 2 * code.len() + 65536 < PREPARATION_CPU_BYTES,
            "Charles statues bounded upload decode"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        self.poll_device_loss()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = (|| -> Result<_> {
            let Programs { layout, empty_layout, pipelines } = match programs {
                Some(p) => { p.check(self)?; p.statues.clone() }
                None => self.charles_compiler()?.statues(code)?,
            };
            let vertices = crate::buffer_upload::create(
                &self.device,
                "Charles statues complete Source family",
                bytemuck::cast_slice(&source.vertices),
                wgpu::BufferUsages::VERTEX,
            )?;
            let indices = crate::buffer_upload::create(
                &self.device,
                "Charles statues actual indices",
                bytemuck::cast_slice(&source.indices),
                wgpu::BufferUsages::INDEX,
            )?;
            let materials = [
                crate::buffer_upload::create(
                    &self.device,
                    "Source stone roughness",
                    bytemuck::cast_slice(&[0.95f32, 0., 0., 0., 0., 0., 0., 0.]),
                    wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                )?,
                crate::buffer_upload::create(
                    &self.device,
                    "Source bronze texture factors",
                    bytemuck::cast_slice(&[1f32, 1., 1., 0., 0., 0., 0., 0.]),
                    wgpu::BufferUsages::UNIFORM,
                )?,
            ];
            let textures = std::array::from_fn(|i| {
                crate::native_asphalt::image::prepare_image(
                    &self.device,
                    &self.queue,
                    &pixels[i],
                    sizes[i][0],
                    sizes[i][1],
                    formats[i],
                    4,
                )
            });
            let views = textures
                .each_ref()
                .map(|t| t.create_view(&Default::default()));
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("glTF default repeat trilinear"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            let binds = std::array::from_fn(|i| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Source statue stone or photographed bronze"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &views[if i == 0 { 1 } else { 0 }],
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: materials[i].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&views[1]),
                        },
                    ],
                })
            });
            let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Charles statues empty"),
                layout: &empty_layout,
                entries: &[],
            });
            Ok(Ready {
                source: Arc::downgrade(source),
                asset: source.identity(),
                owner: self.lighting_owner.clone(),
                atmosphere: shared.token.clone(),
                samples,
                vertices,
                indices,
                textures,
                materials,
                binds,
                empty,
                pipelines,
                groups: source.groups.clone(),
            })
        })();
        // Pop both in LIFO even if a mapped upload failed inside the closure.
        let validation = validation.pop();
        let oom = oom.pop();
        let polled = crate::charles_programs::UploadCredit::submit(self, credit, GPU_ALLOWANCE_BYTES);
        let validation = validation.await;
        let oom = oom.await;
        polled?;
        self.poll_device_loss()?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Charles statues GPU prepare {validation:?} {oom:?}"
        );
        result
    }
    pub fn install_charles_statues(&mut self, ready: Ready, source: &Prepared) -> Result<()> {
        ready.check(self)?;
        ensure!(
            source.same_asset(&ready.asset),
            "Charles statues install actual source"
        );
        self.charles_statues = Some(ready);
        if let Some(shared) = &self.shared_atmosphere {
            *shared.sun_shadows.last.lock().unwrap() = None;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct Programs {
    layout: wgpu::BindGroupLayout,
    empty_layout: wgpu::BindGroupLayout,
    pipelines: [[crate::sun_shadows::Pipeline; 2]; 2],
}

impl crate::charles_programs::Compiler {
    pub(crate) fn statues(&self, code: String) -> Result<Programs> {
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source Charles statues sandstone Standard"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.quality);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Charles statues original JPEG material"),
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
                        binding: 3,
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
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(32),
                        },
                        count: None,
                    },
                ],
            });
        let empty_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Charles statues unused group"),
                    entries: &[],
                });
        let pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Charles statues real pass camera/lighting"),
                    bind_group_layouts: &[
                        Some(&self.camera_layout),
                        Some(&layout),
                        Some(&empty_layout),
                        Some(&self.atmosphere),
                    ],
                    immediate_size: 0,
                });
        let attrs =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4];
        let pipeline = |count, cull| {
            crate::sun_shadows::Pipeline::new(
                &self.device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Charles statues double side Standard and sun depth"),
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
                        cull_mode: cull,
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
        let pipelines = [
            [
                pipeline(self.samples, Some(wgpu::Face::Back)),
                pipeline(1, Some(wgpu::Face::Back)).fixed_samples(),
            ],
            [pipeline(self.samples, None), pipeline(1, None).fixed_samples()],
        ];
        Ok(Programs { layout, empty_layout,
            pipelines,
        })
    }
}
