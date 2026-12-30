//! Source surveyed pavement mosaic, sharing actual GRIT/weather/light owners.
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::pavement_assets as assets;
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
pub const GPU_BYTES: u64 = assets::GPU_BYTES;
pub const PREPARATION_BYTES: u64 = 24 * 1024 * 1024;
pub fn shader() -> Result<String> {
    pavement_shader(crate::source_mirror::wet_gloss())
}
fn pavement_shader(gloss: bool) -> Result<String> {
    let full = crate::native_asphalt::shader()?;
    let at = full
        .find("fn road_surface")
        .context("pavement shared ground shader seam")?;
    let mut s = full[..at].to_owned();
    let start = s
        .find("struct Output")
        .context("pavement vertexOutput seam")?;
    let end = start + s[start..].find("};").context("pavement vertexOutput end")?;
    // Keep the laying angle constant as the triangle moves across the screen.
    s.insert_str(end, "@location(6) @interpolate(flat) lay:f32,");
    ensure!(
        s.matches("@location(2) color: vec3<f32>)").count() == 1,
        "pavement vertexinput seam"
    );
    s = s.replace(
        "@location(2) color: vec3<f32>)",
        "@location(2) color: vec3<f32>,@location(3) lay:vec2<f32>)",
    );
    ensure!(
        s.matches("out.view_depth=out.clip.w;return out;").count() == 1,
        "pavement vertexlay seam"
    );
    s = s.replace(
        "out.view_depth=out.clip.w;return out;",
        "out.lay=lay.x;out.view_depth=out.clip.w;return out;",
    );
    Ok(format!(
        "{s}\nconst wet_mosaic = {gloss};\n{}\n{}",
        include_str!("car_probe/lamps.wgsl"),
        include_str!("../../../shaders/native_pavement.wgsl")
    ))
}
#[test]
fn wet_stone_optics_use_the_existing_shadow_atlas_in_both_pavement_pipelines() {
    for gloss in [false, true] {
        let base = pavement_shader(gloss).unwrap();
        let code = crate::source_mirror::ground_shader_variant(&base, gloss).unwrap();
        assert_eq!(code.matches("fn probe_lamps(").count(), 1);
        assert!(code.contains(&format!("const wet_mosaic = {gloss};")));
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        ).validate(&module).unwrap();
    }
}

pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipeline: [crate::antialiasing::Pipeline; 2],
    pub(crate) bind: wgpu::BindGroup,
    pub(crate) layout: wgpu::BindGroupLayout,
    _textures: [wgpu::Texture; 3],
}
impl Ready {
    pub(crate) fn check(&self, owner: &Arc<()>, shared: &Arc<()>, samples: u32) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner)
                && Arc::ptr_eq(&self.shared, shared)
                && self.samples == samples,
            "pavement resource owner/sample mismatch"
        );
        Ok(())
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, double: bool) {
        pass.set_pipeline(&self.pipeline[usize::from(double)]);
        pass.set_bind_group(1, &self.bind, &[]);
    }
}
pub(crate) fn layout_entries()->[wgpu::BindGroupLayoutEntry;8]{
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
    let mut far=entries[1];far.binding=5;
    let mut relief=entries[1];relief.binding=6;
    let mut sampler=entries[3];sampler.binding=7;
    [entries[0],entries[1],entries[2],entries[3],entries[4],far,relief,sampler]
}
impl crate::Renderer {
    // These families can compile together without overlapping two texture uploads.
    // Landmarks own only a layout, a 16-byte uniform and a sampler here.
    #[cfg(not(target_arch="wasm32"))]
    pub async fn prepare_pavement_and_landmarks(
        &mut self, source:&assets::Prepared,samples:u32,
    )->(Result<()>,Result<()>) {
        use crate::antialiasing::street_variants;
        // The two pavement and four landmark variants each start their
        // own workers. Keep the existing DX12 pairing policy.
        let overlap = if self.adapter.get_info().backend == wgpu::Backend::Dx12 { 4 } else { 6 };
        if street_variants::lanes(&self.adapter) < overlap {
            return (self.prepare_native_pavement(source,samples).await,
                self.prepare_native_landmarks(samples).await);
        }
        if let Err(error)=self.ensure_ground_mirror().await {
            return (Err(error),self.prepare_native_landmarks(samples).await);
        }
        let (pavement,landmarks)={
            let renderer=&*self;
            let (pavement,landmarks)=street_variants::pair(
                ||renderer.compile_pavement(source,samples),
                ||renderer.compile_landmarks(samples),
            );
            // Scopes were popped on the creating threads. Wait and publish
            // independently on the renderer owner, even after a sibling failure.
            let pavement=match pavement {Ok(wait)=>wait.await,Err(e)=>Err(e)};
            let landmarks=match landmarks {Ok(wait)=>wait.await,Err(e)=>Err(e)};
            (pavement,landmarks)
        };
        (pavement.and_then(|ready|self.install_pavement(ready)),
         landmarks.and_then(|ready|self.install_landmarks(ready)))
    }

    pub async fn prepare_native_pavement(
        &mut self,
        source: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        self.ensure_ground_mirror().await?;
        let ready=self.compile_pavement(source,samples)?.await?;
        self.install_pavement(ready)
    }

    pub(crate) fn compile_pavement(&self,source:&assets::Prepared,samples:u32)
        ->Result<impl Future<Output=Result<Ready>> + '_> {
        crate::source_shaders::require_world_extension(&self.device)?;
        self.next_source_generation()?;
        ensure!(self.native_pavement.is_none(), "pavement already prepared");
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("pavement needs actual shared atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("pavement shared light")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        ensure!(
            [1, 2, 4, 8].contains(&samples),
            "pavement sample count unsupported"
        );
        let ground = self
            .native_asphalt
            .as_ref()
            .context("pavement requires actual shared GRIT/weather kit")?;
        ground.check(&self.lighting_owner, &shared.token, samples)?;
        let limits = self.device.limits();
        ensure!(
            limits.max_texture_dimension_2d >= assets::CLOSE_WIDTH
                && limits.max_bind_groups >= 4
                && limits.max_sampled_textures_per_shader_stage >= 8
                && limits.max_samplers_per_shader_stage >= 5,
            "pavement resource limits"
        );
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rg8Unorm,
        ] {
            crate::building_plaster_mips::validate_format(
                self.adapter.get_texture_format_features(format),
                self.adapter.get_downlevel_capabilities().flags,
            )?;
        }
        ensure!(
            GPU_BYTES + assets::BASE_BYTES as u64 + 12 <= PREPARATION_BYTES,
            "pavement cold upload/mip overlap"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scan_picture=self.picture(source.close(),[assets::CLOSE_WIDTH,assets::CLOSE_WIDTH],true)?;
        let relief_picture=self.picture(source.relief(),[assets::RELIEF_WIDTH,assets::RELIEF_WIDTH],true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let scan = scan_picture.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let far = crate::native_asphalt::image::prepare_image(
            self,
            source.far(),
            1024,
            1024,
            wgpu::TextureFormat::Rgba8Unorm,
            4,
        );
        let relief = relief_picture.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let entries = layout_entries();
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source pavement scan/grit/frame"),
                entries: &entries,
            });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pavement Source repeat linear mip aniso4"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pavement shared noise/GRIT linear repeat"),
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let far_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source pavement far stones aniso8"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(8),
            ..Default::default()
        });
        let fv = far.create_view(&Default::default());
        let rv = relief.create_view(&Default::default());
        let sv = scan.create_view(&Default::default());
        let gv = ground.grit_view();
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained pavement material"),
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
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&fv),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&rv),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&far_sampler),
                },
            ],
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pavement shared camera/atmosphere"),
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
                label: Some("Source pavement Lambert scan/weather"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        use crate::antialiasing::street_variants;
        let (pipeline, worker) = street_variants::prepare(self, |i| {
            let double = i == 1;
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("pavement unchanged ground HDR/depth"),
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
                            "fs_pavement_double"
                        } else {
                            "fs_pavement"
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
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Less),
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
        }, street_variants::pop);
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        Ok(async move {
            crate::gpu_ready::wait(&self.device, &self.queue, submission, &self.device_loss, &self.lighting_owner, Duration::from_secs(30), "bounded native_pavement resource preparation").await?;
            let validation = validation.await;
            let oom = oom.await;
            for errors in worker { errors.await?; }
            self.device_loss
                .poll_and_check(&self.device, &self.lighting_owner)?;
            ensure!(
                validation.is_none() && oom.is_none(),
                "pavement prepare {validation:?} {oom:?}"
            );
            Ok(Ready {
                owner: self.lighting_owner.clone(),
                shared: shared.token.clone(),
                samples,
                pipeline,
                bind,layout,
                _textures: [scan, far, relief],
            })
        })
    }

    pub(crate) fn install_pavement(&mut self,ready:Ready)->Result<()> {
        self.poll_device_loss()?;
        let generation=self.next_source_generation()?;
        self.native_pavement=Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_pavement_ready(&self) -> bool {
        self.native_pavement.is_some()
    }
    pub fn retained_native_pavement_gpu_bytes(&self) -> u64 {
        self.native_pavement.as_ref().map_or(0,|r|r._textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum())
    }
    pub fn world_pavement_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| &p.chunks)
            .filter(|c| c.material == sop_world::MaterialFamily::Pavement)
            .count()
    }
}
