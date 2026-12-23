use super::*;
use wgpu::util::DeviceExt;
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    ensure!(
        l.max_buffer_size >= paving::POSE_BYTES.max(street::BUFFER)
            && l.max_storage_buffer_binding_size >= paving::POSE_BYTES
            && l.max_storage_buffers_per_shader_stage >= 1
            && l.max_uniform_buffers_per_shader_stage >= 4
            && l.max_vertex_buffer_array_stride >= 44
            && l.max_vertex_attributes >= 4
            && l.max_bind_groups >= 4
            && l.max_bindings_per_bind_group >= 8
            && l.max_texture_dimension_2d >= 2048
            && l.max_sampled_textures_per_shader_stage >= 8
            && l.max_samplers_per_shader_stage >= 4,
        "bin geometry/material/binding limits"
    );
    Ok(())
}
fn bounds(points: impl Iterator<Item = [f32; 3]>) -> Result<[[f32; 3]; 2]> {
    let mut b = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for p in points {
        ensure!(p.into_iter().all(f32::is_finite), "bin geometry nonfinite");
        for k in 0..3 {
            b[0][k] = b[0][k].min(p[k]);
            b[1][k] = b[1][k].max(p[k]);
        }
    }
    ensure!(
        b.into_iter().flatten().all(f32::is_finite),
        "bin model bounds absent"
    );
    Ok(b)
}
impl Renderer {
    pub async fn prepare_furniture_bins(
        &self,
        s: &PreparedBins,
        a: &CanonicalBinAtlas,
    ) -> Result<ReadyBins> {
        ensure!(
            !cfg!(target_arch = "wasm32"),
            "bin NativeSunHemi preparation awaits independent browser qualification"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        validate_limits(&self.device.limits())?;
        ensure!(
            s.street().len() == 3576
                && s.overview().len() == 108
                && a.upload.len() == textures::BASE_BYTES,
            "complete canonical bin source required"
        );
        let bounds = [
            bounds(s.street().iter().map(|v| v.position))?,
            bounds(s.overview().iter().map(|v| v.position))?,
        ];
        let scene = self
            .source_scene
            .as_ref()
            .context("bins require installed source scene")?;
        self.check_source_owner(scene)?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("bins require actual source lighting")?;
        let shared = if scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost {
            &self
                .shared_atmosphere
                .as_ref()
                .context("bins require actual atmosphere")?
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
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let picture=self.picture(&a.upload,[1024,1024],true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let texture = picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("retained bin matrices/wear"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(paving::POSE_BYTES),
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
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("source bin atlas"),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 4,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 5,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained bin1024 mat4 stream"),
            size: paving::POSE_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let options = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("actual source WEAR/native view16"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pose_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained bin pose bind"),
            layout: &pose_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: options.as_entire_binding(),
                },
            ],
        });
        let sampler = self
            .device
            .create_sampler(&crate::formed_sedan::textures::sampler(true));
        let street_bank=street::Bank::upload(self,&material_layout,&sampler)?;
        let props_bank=props::Bank::upload(self,&material_layout,&sampler,&street_bank)?;
        let material_bind=street_bank.bind(self,&material_layout,&sampler,&texture);
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bin source world layouts"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&pose_layout),
                    Some(&material_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("source bins standard/wear NativeSunHemi"),
                source: wgpu::ShaderSource::Wgsl(shader(scene.profile()).into()),
            },self.shadow_quality());
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare(self, |i| {
            const STREET: [wgpu::VertexAttribute; 4] =
                wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
            const OVERVIEW: [wgpu::VertexAttribute; 3] =
                wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
            const PROP: [wgpu::VertexAttribute; 4] =
                wgpu::vertex_attr_array![0=>Snorm16x4,1=>Snorm8x4,2=>Unorm8x4,3=>Snorm16x2];
            crate::sun_shadows::Pipeline::with_alpha(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("retained source bin LOD"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(["vs_street", "vs_overview", "vs_prop", "vs_prop"][i]),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: [44, 36, props::STRIDE, props::STRIDE][i],
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: [&STREET[..], &OVERVIEW, &PROP, &PROP][i],
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(["fs_bin", "fs_bin", "fs_prop", "fs_pane"][i]),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            // Panes go over what is already there.
                            blend: (i == 3).then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: (i != 3).then_some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(i != 3),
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
                }, (i == 2).then_some("fs_prop_shadow"))
        }, street_variants::pop);
        let paving=paving::upload(&self.device);
        let vertices = [
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actual source street bin44"),
                    contents: bytemuck::cast_slice(s.street()),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actual source overview bin36"),
                    contents: bytemuck::cast_slice(s.overview()),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
        ];
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers { errors.await?; }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "bin GPU preparation failed: {validation:?} {oom:?}"
        );
        let ready = ReadyBins {
            model: s.identity(),
            atlas: Arc::clone(&a.owner),
            renderer: Arc::clone(&self.hatch_owner),
            generation: self.source_generation,
            scene: Arc::clone(scene.city_token()),
            lighting: Arc::clone(light.atmosphere_resources().3),
            profile: scene.profile(),
            samples: scene.sample_count(),
            vertices,
            paving,
            street_bank,
            props_bank,
            poses,
            options,
            season: 0.,
            pose_bind,
            material_bind,
            _texture: texture,
            pipelines,
            bounds,
            frame: Frame::new(),
        };
        ensure!(
            ready.retained_gpu_bytes() == OWNED_GPU_BYTES-street::TEXTURES+ready.street_bank.texture_bytes()-props::TEXTURES+ready.props_bank.texture_bytes()-textures::GPU_BYTES+crate::texture_resolution::rgba_texture_bytes(&ready._texture),
            "bin exact logical GPU bytes"
        );
        ready.check(self)?;
        Ok(ready)
    }
}
