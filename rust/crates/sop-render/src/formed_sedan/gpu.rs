use super::*;
use crate::{
    building_plaster_mips as mips,
    canonical_hash::{digest, sha256},
};

pub(super) fn validate_source(s: &PreparedFormedSedan, l: &wgpu::Limits) -> Result<()> {
    validate_limits(l)?;
    ensure!(
        s.body.class == sop_core::vehicle::FourWheelClass::Sedan
            && s.body.bytes() <= MAX_GEOMETRY_BYTES
            && s.body.vertices.len() == 84006
            && s.body.indices.len() == 368424
            && s.body.draws.len() == 2,
        "complete formed geometry cap/counts"
    );
    ensure!(
        s.body.vertices.len() * 52 <= l.max_buffer_size as usize
            && s.body.indices.len() * 4 <= l.max_buffer_size as usize,
        "formed individual buffer limit"
    );
    ensure!(
        sha256(bytemuck::cast_slice(&s.body.vertices))
            == digest(b"ac7b786c6f9309c361fe071452021c564a5802c58c999cce0984f26a007f7817")
            && sha256(bytemuck::cast_slice(&s.body.indices))
                == digest(b"14c90fbbcd4972906ce55abb79664ed5004be689d2fbf8966cd93ebadb5cdffc"),
        "formed complete canonical geometry changed"
    );
    ensure!(
        s.body.draws[0].indices == (0..355320)
            && s.body.draws[0].surface == sop_world::models::near_traffic::Surface::Opaque
            && s.body.draws[1].indices == (355320..368424)
            && s.body.draws[1].surface == sop_world::models::near_traffic::Surface::Glazing,
        "formed source draw groups changed"
    );
    Ok(())
}
fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

/// Same literal Three187 previous-array-layer mip shader as the qualified
/// plaster helper, for the actual rectangular sRGB/linear source formats.
pub(crate) fn upload_mips(
    r: &Renderer,
    encoder: &mut wgpu::CommandEncoder,
    rgba: &[u8],
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    upload_mips_levels(r,encoder,rgba,width,height,format,10)
}
#[allow(clippy::too_many_arguments,reason="Actual bounded rectangular Source mip recipe")]
pub(crate) fn upload_mips_levels(r:&Renderer,encoder:&mut wgpu::CommandEncoder,rgba:&[u8],width:u32,height:u32,format:wgpu::TextureFormat,levels:u32)->wgpu::Texture{
    let texture = r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("source formed Sedan complete texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: mips::USAGES,
        view_formats: &[],
    });
    r.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let layout = r
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("source formed mip layout"),
            entries: &mips::layout_entries(),
        });
    let pipeline_layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("source formed mip pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
    let shader = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("literal Three187 mip WGSL"),
        source: wgpu::ShaderSource::Wgsl(mips::WGSL.into()),
    });
    let pipeline = crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("source formed exact format mip chain"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("mainVS"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("main_2d_array"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
    let sampler = r.device.create_sampler(&mips::mip_sampler());
    let flip = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source noFlip16 already uploaded native rows"),
        size: crate::building_plaster_mips::NO_FLIP_BYTES,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    for level in 0..levels-1 {
        let src = texture.create_view(&wgpu::TextureViewDescriptor{label:Some("source previous single mip array view"),dimension:Some(wgpu::TextureViewDimension::D2Array),base_mip_level:level,mip_level_count:Some(1),base_array_layer:0,array_layer_count:Some(1),..Default::default()});
        let dst = texture.create_view(&wgpu::TextureViewDescriptor{label:Some("source next single mip destination"),dimension:Some(wgpu::TextureViewDimension::D2),base_mip_level:level+1,mip_level_count:Some(1),base_array_layer:0,array_layer_count:Some(1),..Default::default()});
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cold previous mip source binding"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&src),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: flip.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cold source formed mip draw"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &dst,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
    texture
}
impl Renderer {
    /// Cold, complete and UNINSTALLED family. Parent owns atomic draw routing.
    pub async fn prepare_formed_sedan(&self, s: &PreparedFormedSedan) -> Result<ReadyFormedSedan> {
        self.prepare_formed_sedan_profile(s,Profile::NativeSunHemi).await
    }
    /// Explicit browser request; exactly the same authenticated geometry,
    /// material, real device limits and source lighting contract as Native.
    pub async fn prepare_formed_sedan_portable(&self,s:&PreparedFormedSedan)->Result<ReadyFormedSedan>{
        self.prepare_formed_sedan_profile(s,Profile::PortableSunHemi).await
    }
    async fn prepare_formed_sedan_profile(&self,s:&PreparedFormedSedan,preparation:Profile)->Result<ReadyFormedSedan>{
        ensure!(
            !cfg!(target_arch = "wasm32")||preparation==Profile::PortableSunHemi,
            "browser formed preparation requires explicit portable request"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        validate_source(s, &self.device.limits())?;
        let scene = self
            .source_scene
            .as_ref()
            .context("formed family requires an installed source scene")?;
        self.check_source_owner(scene)?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("formed actual shared lighting missing")?;
        let shared = if scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost {
            &self
                .shared_atmosphere
                .as_ref()
                .context("formed actual atmosphere missing")?
                .layout
        } else {
            light.layout()
        };
        crate::source_scene::validate_multisample_formats(
            self.adapter.get_texture_format_features(SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            scene.sample_count(),
        )?;
        ensure!(
            self.adapter
                .get_texture_format_features(SCENE_FORMAT)
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE),
            "formed HDR glazing blend unsupported"
        );
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ] {
            mips::validate_format(
                self.adapter.get_texture_format_features(format),
                self.adapter.get_downlevel_capabilities().flags,
            )?;
        }
        let bases = textures::decode(s)?;
        let hatch = self
            .hatch
            .as_ref()
            .context("formed genuine plate atlas missing")?;
        let (registration, registration_sampler, shared_registration_bytes) =
            hatch.registration_resources();
        let source_code = shader(scene.profile());
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("complete formed material cold preparation"),
            });
        let instrument = upload_mips(
            self,
            &mut encoder,
            &bases.instruments,
            512,
            256,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let weave = upload_mips(
            self,
            &mut encoder,
            &bases.upholstery,
            512,
            512,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let storage_bytes = (MAX_INSTANCES * POSE_BYTES) as u64;
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("formed 1024 retained source poses416 with actual blow rows"),
            size: storage_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let weather = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("formed actual native wet/snow16"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("formed shared source pose/weather"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(storage_bytes),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(16),
                        },
                        count: None,
                    },
                ],
            });
        let pose_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("formed one shared source pose binding"),
            layout: &pose_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: weather.as_entire_binding(),
                },
            ],
        });
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("formed shared genuine plate/instrument/weave"),
                    entries: &crate::car_environment::with_entries(&[
                        texture_entry(0),
                        sampler_entry(1),
                        texture_entry(2),
                        sampler_entry(3),
                        texture_entry(4),
                        sampler_entry(5),
                    ]),
                });
        let environment = self.car_environment()?;
        let [e0, e1, e2] = environment.entries();
        let plate_view = registration.create_view(&Default::default());
        let instrument_view = instrument.create_view(&Default::default());
        let weave_view = weave.create_view(&Default::default());
        let instrument_sampler = self.device.create_sampler(&textures::sampler(true));
        let weave_sampler = self.device.create_sampler(&textures::sampler(false));
        let material_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("formed one complete material binding"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&plate_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(registration_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&instrument_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&instrument_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&weave_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&weave_sampler),
                },
                e0,
                e1,
                e2,
            ],
        });
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("source formed NativeSunHemi forward shader"),
                source: wgpu::ShaderSource::Wgsl(source_code.into()),
            });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("formed existing camera80/sharedgroup3"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&pose_layout),
                    Some(&material_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let pipelines = [false, true].map(|glass| {
            crate::sun_shadows::Pipeline::new(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("formed coachwork/coachglass forward"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(crate::near_city_cars::vertex_layout())],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(if glass { "fs_glazing" } else { "fs_opaque" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!glass),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: scene.sample_count(),
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        });
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("complete formed Sedan52B geometry"),
                contents: bytemuck::cast_slice(&s.body.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("complete formed Sedan all source indices"),
                contents: bytemuck::cast_slice(&s.body.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let submission = self.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,PREPARATION_WAIT,"formed complete GPU acknowledgement").await?;
        let validation = validation.await;
        let oom = oom.await;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "formed complete GPU family preparation failed: {validation:?} {oom:?}"
        );
        let ready = ReadyFormedSedan {
            owner: s.identity(),
            instrument: s.instruments().unwrap().identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            lighting: light.atmosphere_resources().3.clone(),
            profile: scene.profile(),preparation,
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            weather,
            pose_bind,
            material_bind,
            pipelines,
            _textures: [instrument, weave],
            registration: registration.clone(),
            shared_registration_bytes,
            opaque: 0..355320,
            glass: 355320..368424,
            staging: Staging::new(),
            count: 0,
            camera: None,
            cockpit: None,
            environment: environment.token.clone(),
        };
        ensure!(
            ready.retained_gpu_bytes() == OWNED_GPU_BYTES,
            "formed exact owned GPU accounting"
        );
        ready.check(self, s)?;
        Ok(ready)
    }
}
