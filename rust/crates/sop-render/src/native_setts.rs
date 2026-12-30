//! Source surveyed setts mosaic, sharing actual GRIT/weather/light owners.
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
pub mod assets;
mod filtering;
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
pub const GPU_BYTES: u64 = assets::GPU_BYTES;
pub const PREPARATION_BYTES: u64 = 12 * 1024 * 1024;
pub fn shader() -> Result<String> {
    let full = crate::native_asphalt::shader()?;
    let at = full
        .find("fn road_surface")
        .context("setts shared ground shader seam")?;
    let mut s = full[..at].to_owned();
    let start = s.find("struct Output").context("setts vertexOutput seam")?;
    let end = start + s[start..].find("};").context("setts vertexOutput end")?;
    // Constant per triangle. Interpolation error in the angle rotates coordinates
    // kilometres from the map origin, moving millimetre-wide joints in motion.
    s.insert_str(end, "@location(6) @interpolate(flat) lay:f32,");
    ensure!(
        s.matches("@location(2) color: vec3<f32>)").count() == 1,
        "setts vertexinput seam"
    );
    s = s.replace(
        "@location(2) color: vec3<f32>)",
        "@location(2) color: vec3<f32>,@location(3) lay:vec2<f32>)",
    );
    ensure!(
        s.matches("out.view_depth=out.clip.w;return out;").count() == 1,
        "setts vertexlay seam"
    );
    s = s.replace(
        "out.view_depth=out.clip.w;return out;",
        // The spare road UV carries whole degrees and distance. Unpack
        // before interpolation; all three corners agree on the heading.
        // paint_hold is available on the stone pass (paint has its own).
        r#"out.lay=lay.x;
        out.paint_hold=vec4(0.,0.,0.,64.);
        if(lay.y>=32.){
            let tag=floor(lay.y/32.);
            let azimuth=radians(tag-1.);
            let along=vec2(cos(azimuth),sin(azimuth));
            out.paint_hold=vec4(along,dot(vec2(out.world.x,-out.world.z),along),lay.y-tag*32.);
        }
        out.view_depth=out.clip.w;return out;"#,
    );
    Ok(format!(
        "{}\n{}",
        s,
        include_str!("../../../shaders/native_setts.wgsl")
    ))
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipeline: [crate::antialiasing::Pipeline; 4],
    pub(crate) bind: wgpu::BindGroup,
    pub(crate) layout:wgpu::BindGroupLayout,
    _texture: wgpu::Texture,
}
impl Ready {
    pub(crate) fn check(&self, owner: &Arc<()>, shared: &Arc<()>, samples: u32) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner)
                && Arc::ptr_eq(&self.shared, shared)
                && self.samples == samples,
            "setts resource owner/sample mismatch"
        );
        Ok(())
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, double: bool, area: bool) {
        pass.set_pipeline(&self.pipeline[usize::from(double) + 2 * usize::from(area)]);
        pass.set_bind_group(1, &self.bind, &[]);
    }
}
impl crate::Renderer {
    pub async fn prepare_native_setts(
        &mut self,
        source: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        crate::source_shaders::require_world_extension(&self.device)?;
        let generation = self.next_source_generation()?;
        ensure!(self.native_setts.is_none(), "setts already prepared");
        self.ensure_ground_mirror().await?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("setts needs actual shared atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("setts shared light")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        ensure!(
            [1, 2, 4, 8].contains(&samples),
            "setts sample count unsupported"
        );
        let ground = self
            .native_asphalt
            .as_ref()
            .context("setts requires actual shared GRIT/weather kit")?;
        ground.check(&self.lighting_owner, &shared.token, samples)?;
        let limits = self.device.limits();
        ensure!(
            limits.max_texture_dimension_2d >= assets::WIDTH
                && limits.max_bind_groups >= 4
                && limits.max_sampled_textures_per_shader_stage >= 8
                && limits.max_samplers_per_shader_stage >= 5,
            "setts resource limits"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        ensure!(
            GPU_BYTES + assets::BASE_BYTES as u64 + 12 <= PREPARATION_BYTES,
            "setts cold upload/mip overlap"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scan_picture=self.picture(source.close(),[assets::WIDTH,assets::WIDTH],true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let scan = scan_picture.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(48),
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
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source setts scan/grit/frame"),
                entries: &entries,
            });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("setts Source repeat linear mip aniso4"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("setts shared noise/GRIT linear repeat"),
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sv = scan.create_view(&Default::default());
        let gv = ground.grit_view();
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained setts material"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ground.frame_buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sv),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&gv),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&noise),
                },
            ],
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("setts shared camera/atmosphere"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(self.ground_mirror_layout()?),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let code = crate::source_mirror::ground_shader(&shader()?)?;
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source setts Lambert scan/weather"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        use crate::antialiasing::street_variants;
        let make = |i: usize| {
            let double = i % 2 == 1;
            let area = i >= 2;
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("setts unchanged ground HDR/depth"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 44,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(if double {
                            "fs_setts_double"
                        } else {
                            "fs_setts"
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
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
                        depth_write_enabled: Some(!area),
                        depth_compare: Some(if area {
                            wgpu::CompareFunction::LessEqual
                        } else {
                            wgpu::CompareFunction::Less
                        }),
                        stencil: Default::default(),
                        bias: if area {
                            wgpu::DepthBiasState {
                                constant: -8,
                                slope_scale: -2.,
                                clamp: 0.,
                            }
                        } else {
                            Default::default()
                        },
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        };
        // The two depth states share their shaders. Keep each pair on
        // one DX12 worker so the second request hits the compiled stages.
        let (pipeline, worker) = if cfg!(windows) && self.adapter.get_info().backend == wgpu::Backend::Dx12 {
            let ([[front, area_front], [double, area_double]], worker) =
                street_variants::prepare(self, |i| [make(i), make(i + 2)], street_variants::pop);
            ([front, double, area_front, area_double], worker)
        } else {
            street_variants::prepare(self, make, street_variants::pop)
        };
        let paint = ground.with_paint_setts(&self.device,self.texture_filtering,Some(&sv));
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(&self.device, &self.queue, submission, &self.device_loss, &self.lighting_owner, Duration::from_secs(30), "bounded native_setts resource preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in worker { errors.await?; }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "setts prepare {validation:?} {oom:?}"
        );
        let ground = self.native_asphalt.as_mut().context("setts paint owner")?;
        ground.bind = paint;
        ground.paint_setts = Some(sv);
        self.native_setts = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            pipeline,
            bind,
            layout,
            _texture: scan,
        });
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_setts_ready(&self) -> bool {
        self.native_setts.is_some()
    }
    pub fn retained_native_setts_gpu_bytes(&self) -> u64 {
        self.native_setts.as_ref().map_or(0,|r|crate::texture_resolution::rgba_texture_bytes(&r._texture))
    }
    pub fn world_setts_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| &p.chunks)
            .filter(|c| {
                matches!(
                    c.material,
                    sop_world::MaterialFamily::Setts | sop_world::MaterialFamily::AreaSetts
                )
            })
            .count()
    }
}
