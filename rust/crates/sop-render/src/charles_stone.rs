//! Source bridgeStoneMap; same shared GRIT/weather, no geometry or physical owner.
crate::antialiasing::visit::fields!(Ready; setts_pipeline, pipelines; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{Renderer, source_scene::SCENE_FORMAT};
use anyhow::{Context, Result, ensure};
use sop_world::{Vertex, bridge_stone::Skin};
use std::sync::{Arc, Weak};
pub const GPU_ALLOWANCE_BYTES: u64 = 8 * 1024 * 1024;
pub const CPU_ALLOWANCE_BYTES: usize = 256 * 1024;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
#[derive(Clone, Copy, Debug)]
pub(crate) struct Input {
    pub street: bool,
    pub cut: [f32; 4],
}
pub struct Ready {
    source: Weak<Skin>,
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    texture: wgpu::Texture,
    cut: wgpu::Buffer,
    bind: wgpu::BindGroup,
    setts_bind: wgpu::BindGroup,
    setts_pipeline: [crate::antialiasing::Pipeline; 2],
    pipelines: [[crate::antialiasing::Pipeline; 2]; 2],
}
const _: () = assert!(2 * (std::mem::size_of::<Ready>() + 4096) < CPU_ALLOWANCE_BYTES);
pub fn shader() -> Result<String> {
    let s = crate::native_asphalt::shader()?;
    let at = s
        .find("fn road_surface")
        .context("Charles shared Source weather seam")?;
    let mut s = s[..at].to_owned();
    ensure!(s.matches("struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};").count()==1,"Charles actual shared World camera/eye layout");
    let o = s.find("struct Output").context("Charles world output")?;
    let end = o + s[o..].find("};").context("Charles world output end")?;
    s.insert_str(end, "@location(6) stone_uv:vec2<f32>,");
    ensure!(
        s.matches("@location(2) color: vec3<f32>)").count() == 1,
        "Charles actual world vertex layout"
    );
    ensure!(
        s.matches("out.view_depth=out.clip.w;return out;").count() == 1,
        "Charles original world vertex result"
    );
    s = s
        .replace(
            "@location(2) color: vec3<f32>)",
            "@location(2) color: vec3<f32>,@location(3) uv:vec2<f32>)",
        )
        .replace(
            "out.view_depth=out.clip.w;return out;",
            "out.stone_uv=uv;out.view_depth=out.clip.w;return out;",
        );
    Ok(format!(
        "diagnostic(off, derivative_uniformity);\n{s}\n{}",
        include_str!("../../../shaders/charles_stone.wgsl")
    ))
}
impl Ready {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        ensure!(
            self.source.strong_count() > 0
                && Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&s.token, &self.shared))
                && r.source_scene
                    .as_ref()
                    .is_some_and(|s| s.sample_count() == self.samples),
            "Charles stone actual renderer/asset lifetime"
        );
        r.device_loss.check_owner(&self.owner)
    }
    pub(crate) fn bind<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        double: bool,
        samples: u32,
        ground: &'a wgpu::BindGroup,
    ) {
        let at = usize::from(samples == 1 && self.samples != 1);
        debug_assert!(samples == 1 || samples == self.samples);
        p.set_pipeline(&self.pipelines[at][usize::from(double)]);
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, ground, &[]);
    }
    pub(crate) fn bind_setts<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, top: bool) {
        p.set_pipeline(&self.setts_pipeline[usize::from(top)]);
        p.set_bind_group(1, &self.setts_bind, &[]);
    }
    pub(crate) fn upload(&self, q: &wgpu::Queue, input: Input) {
        q.write_buffer(&self.cut, 0, bytemuck::cast_slice(&input.cut));
    }
    pub fn gpu_bytes(&self) -> u64 {
        (0..self.texture.mip_level_count())
            .map(|m| u64::from((1024u32 >> m).max(1)) * u64::from((512u32 >> m).max(1)) * 4)
            .sum::<u64>()
            + 16
    }
}
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
}
impl Renderer {
    pub fn charles_stone_ready(&self, source: &Arc<Skin>) -> bool {
        self.charles_stone
            .as_ref()
            .is_some_and(|r| r.source.ptr_eq(&Arc::downgrade(source)) && r.check(self).is_ok())
    }
    pub fn retire_charles_stone(&mut self) {
        self.charles_stone = None;
    }
    pub fn charles_stone_status(&self) -> Option<Status> {
        self.charles_stone.as_ref().map(|r| Status {
            ready: r.check(self).is_ok(),
            gpu_bytes: r.gpu_bytes(),
            cpu_bytes: std::mem::size_of::<Ready>() + 4096,
        })
    }
    pub async fn prepare_charles_stone(&self, source: &Arc<Skin>) -> Result<Ready> {
        self.prepare_charles_stone_with_programs(source, None).await
    }
    pub async fn prepare_charles_stone_with_programs(&self, source: &Arc<Skin>, programs: Option<&crate::charles_programs::Programs>) -> Result<Ready> {
        self.prepare_charles_stone_upload(source, programs, None).await
    }
    pub async fn prepare_charles_stone_upload(
        &self, source: &Arc<Skin>,
        programs: Option<&crate::charles_programs::Programs>,
        credit: Option<crate::charles_programs::UploadCredit>,
    ) -> Result<Ready> {
        crate::source_shaders::require_world_extension(&self.device)?;
        ensure!(self.device.limits().max_inter_stage_shader_variables>=10,"Charles deck shared ground discriminator varying");
        let scene = self
            .source_scene
            .as_ref()
            .context("Charles actual Source scene")?;
        self.check_source_owner(scene)?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("Charles atmosphere")?;
        let asphalt = self
            .native_asphalt
            .as_ref()
            .context("Charles shared GRIT/weather")?;
        asphalt.check(&self.lighting_owner, &shared.token, scene.sample_count())?;
        let setts = self
            .native_setts
            .as_ref()
            .context("Charles genuine shared setts")?;
        setts.check(&self.lighting_owner, &shared.token, scene.sample_count())?;
        let tram = self
            .static_tram
            .as_ref()
            .context("Charles genuine Source deck owner")?;
        tram.check(self)?;
        let setts_code = crate::static_tram::charles_setts_shader()?;
        let code = shader()?;
        let size = image::ImageReader::with_format(
            std::io::Cursor::new(source.bytes()),
            image::ImageFormat::WebP,
        )
        .into_dimensions()?;
        ensure!(
            size == (1024, 512) && self.device.limits().max_texture_dimension_2d >= 1024,
            "Charles genuine sandstone dimensions"
        );
        let rgba_bytes = 1024 * 512 * 4;
        ensure!(
            (code.len() + setts_code.len()) * 2 + 5 * rgba_bytes + CPU_ALLOWANCE_BYTES
                < PREPARATION_BYTES,
            "Charles image/shader CPU preallocation"
        );
        let old = self.charles_stone.as_ref().map_or(0, Ready::gpu_bytes);
        ensure!(
            old + 2796204 + 16 + rgba_bytes as u64 + 20 <= GPU_ALLOWANCE_BYTES,
            "Charles old/new/mip/Queue GPU invoice"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let mut reader = image::ImageReader::with_format(
            std::io::Cursor::new(source.bytes()),
            image::ImageFormat::WebP,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(1024);
        limits.max_image_height = Some(512);
        limits.max_alloc = Some((4 * rgba_bytes) as u64);
        reader.limits(limits);
        let pixels = reader.decode()?.into_rgba8();
        ensure!(
            pixels.len() == rgba_bytes,
            "Charles complete sandstone pixels"
        );
        self.poll_device_loss()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = (|| -> Result<_> {
            let Programs { layout, setts_pipeline, pipelines } = match programs {
                Some(p) => { p.check(self)?; p.stone.clone() }
                None => self.charles_compiler()?.stone(code, setts_code)?,
            };
            let texture = crate::native_asphalt::image::prepare_image(
                &self.device,
                &self.queue,
                &pixels,
                1024,
                512,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                4,
            );
            let view = texture.create_view(&Default::default());
            let grit = asphalt.grit_view();
            let atlas = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Source sandstone repeatS/clampT/trilinear/aniso4"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: self.texture_filtering.authored(4),
                ..Default::default()
            });
            let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Source GRIT/noise"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            let cut = crate::buffer_upload::create(
                &self.device,
                "Source slab cut",
                bytemuck::cast_slice(&[0f32; 4]),
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            )?;
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Authenticated Charles sandstone"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: asphalt.frame_buffer().as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&grit),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&atlas),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&noise),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: cut.as_entire_binding(),
                    },
                ],
            });
            Ok(Ready {
                source: Arc::downgrade(source),
                owner: self.lighting_owner.clone(),
                shared: shared.token.clone(),
                samples: scene.sample_count(),
                texture,
                cut,
                bind,
                setts_bind: setts.bind.clone(),
                setts_pipeline,
                pipelines,
            })
        })();
        let validation = validation.pop();
        let oom = oom.pop();
        let polled = crate::charles_programs::UploadCredit::submit(self, credit, GPU_ALLOWANCE_BYTES);
        let validation = validation.await;
        let oom = oom.await;
        polled?;
        self.poll_device_loss()?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Charles stone GPU prepare {validation:?} {oom:?}"
        );
        result
    }
    pub fn install_charles_stone(&mut self, ready: Ready, source: &Arc<Skin>) -> Result<()> {
        ready.check(self)?;
        ensure!(
            ready.source.ptr_eq(&Arc::downgrade(source)),
            "Charles stone genuine input owner"
        );
        self.charles_stone = Some(ready);
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct Programs {
    layout: wgpu::BindGroupLayout,
    setts_pipeline: [crate::antialiasing::Pipeline; 2],
    pipelines: [[crate::antialiasing::Pipeline; 2]; 2],
}

impl crate::charles_programs::Compiler {
    pub(crate) fn stone(&self, code: String, setts_code: String) -> Result<Programs> {
        let [ground, setts, tram] = self.deck.as_ref().context("Charles deck layouts absent")?;
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source Charles white Lambert/concrete/GRIT"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.quality);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = || wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = || wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let uniform = |n| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(n),
        };
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source stone plus existing GRIT/weather"),
                entries: &[
                    entry(0, uniform(48)),
                    entry(1, texture()),
                    entry(2, texture()),
                    entry(3, sampler()),
                    entry(4, sampler()),
                    entry(5, uniform(16)),
                ],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Charles actual pass camera/atmosphere"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(ground),
                    Some(&self.atmosphere),
                ],
                immediate_size: 0,
            });
        let attrs =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        let pipeline = |samples, double| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source Charles Lambert slab skin"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_charles_stone"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if double { None } else { Some(wgpu::Face::Back) },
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
                })
        };
        let setts_module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source existing Charles deck setts"),
                source: wgpu::ShaderSource::Wgsl(setts_code.into()),
            },self.quality);
        let setts_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Charles original deck bank/layout"),
                    bind_group_layouts: &[
                        Some(&self.camera_layout),
                        Some(setts),
                        Some(tram),
                        Some(&self.atmosphere),
                    ],
                    immediate_size: 0,
                });
        let setts_attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];
        let setts_pipeline = std::array::from_fn(|top| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source Charles existing index-prefix finish"),
                    layout: Some(&setts_layout),
                    vertex: wgpu::VertexState {
                        module: &setts_module,
                        entry_point: Some("vs_static_tram"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 16,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &setts_attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &setts_module,
                        entry_point: Some("fs_charles_setts"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if top == 0 {
                            None
                        } else {
                            Some(wgpu::Face::Back)
                        },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: wgpu::DepthBiasState {
                            constant: -8,
                            slope_scale: -2.,
                            clamp: 0.,
                        },
                    }),
                    multisample: wgpu::MultisampleState {
                        count: self.samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        });
        Ok(Programs { layout,
            setts_pipeline,
            pipelines: [
                [
                    pipeline(self.samples, false),
                    pipeline(self.samples, true),
                ],
                [crate::antialiasing::fixed(pipeline(1, false)), crate::antialiasing::fixed(pipeline(1, true))],
            ],
        })
    }
}
