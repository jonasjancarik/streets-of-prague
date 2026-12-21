//! Immutable Source fence/hedge pages and the shared original photographed kit.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
// Separate textures, uniforms, filtering and draw order for all designs.
// The first four share their vertex, culling, alpha and shadow descriptors.
const SLOT: [usize; 8] = [0, 0, 0, 0, 1, 2, 3, 4];
const DESIGN: [usize; 5] = [0, 4, 5, 6, 7];
pub(crate) const PIPELINE_COUNT: usize = DESIGN.len();

#[test]
fn shared_fence_slots_preserve_every_design_descriptor() {
    for samples in [1, 4] {
        let state = |kind| (
            match kind { 7 => (88, true), 6 => (36, false), _ => (32, false) },
            matches!(kind, 4 | 7), kind == 5 && samples > 1, kind == 5,
        );
        for (kind, &slot) in SLOT.iter().enumerate() {
            assert_eq!(state(kind), state(DESIGN[slot]));
            for (other, &other_slot) in SLOT.iter().enumerate() {
                assert_eq!(slot == other_slot, state(kind) == state(other));
            }
        }
    }
}

mod filtering;
mod fallen;
pub mod assets;
use anyhow::{Context, Result, ensure};
use sop_world::{
    mapped_fences::{Part, Prepared},
    streaming::Ticket,
};
use std::{sync::Arc, time::Duration};
#[derive(Clone, Copy, Debug)]
pub struct Input {
    values: [[f32; 4]; 3],
    pub street: bool,
    pub detail: bool,
    pub photo_focus: Option<[f64; 2]>,
}
impl Input {
    pub fn from_source(
        day: f64,
        conditions: sop_core::weather::Conditions,
        time: f64,
        street: bool,
        detail: bool,
    ) -> Result<Self> {
        let s = sop_core::season::Season::at(day).context("fence actual season")?;
        ensure!(time.is_finite() && time >= 0., "fence actual visual time");
        let storm = conditions.storm;
        ensure!(
            [conditions.wet, conditions.cover, storm]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "fence actual weather"
        );
        let w = [1.5 + 5. * storm, 0.6 + 2. * storm];
        let len = w[0].hypot(w[1]);
        let values = [
            [
                (1. + 0.12 * s.fresh - 0.05 * s.cold) as f32,
                (1. + 0.12 * s.fresh - 0.1 * s.cold) as f32,
                (1. - 0.1 * s.fresh - 0.12 * s.cold) as f32,
                0.,
            ],
            [
                conditions.wet as f32,
                conditions.cover as f32,
                time as f32,
                0.,
            ],
            [
                (w[0] / len) as f32,
                (w[1] / len) as f32,
                (0.3 + 0.7 * storm) as f32,
                0.,
            ],
        ];
        ensure!(
            values.iter().flatten().all(|x| x.is_finite()),
            "fence finite frame conversion"
        );
        Ok(Self {
            values,
            photo_focus: None,
            street,
            detail,
        })
    }
}
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s
        .find("struct Camera")
        .context("fence shared light prefix")?;
    Ok(format!(
        "{}\n{}\n{}",
        &s[..at],
        include_str!("../../../shaders/mapped_fences.wgsl"),
        crate::sun_shadows::FENCE_SHADOW
    ))
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipelines: Vec<crate::sun_shadows::Pipeline>,
    binds: Vec<wgpu::BindGroup>,
    frame: crate::frame_uniform::FrameUniform<48>,
    _textures: Vec<wgpu::Texture>,
    _materials: Vec<wgpu::Buffer>,
    texture_bytes: u64,
}
impl Ready {
    pub(crate) fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&s.token, &self.shared)),
            "fence actual Renderer/atmosphere owner"
        );
        if let Some(s) = &r.source_scene {
            ensure!(s.sample_count() == self.samples, "fence actual samples");
        }
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn upload(&self, q: &wgpu::Queue, input: Input, stats: &mut crate::diagnostics::DrawStats) {
        self.frame.upload(q, bytemuck::cast_slice(&input.values), stats);
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,pages:&'a std::collections::BTreeMap<Ticket,crate::pages::Page>,matrix:[[f32;4];4],stats:&mut crate::diagnostics::DrawStats){
       for part in pages.values().filter(|p|p.ready&&p.fence_source).flat_map(|p|&p.fences){if !matches!(part.kind,1|3|4)||!part.visible(matrix){continue;}pass.set_pipeline(self.pipelines[SLOT[part.kind]].depth_ref());pass.set_bind_group(1,&self.binds[part.kind],&[]);pass.set_vertex_buffer(0,part.vertices.slice(..));pass.draw(0..part.count,0..part.instances);stats.world_draws+=1;stats.triangles+=u64::from(part.count)/3;}
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, crate::pages::Page>,
        camera: crate::CameraUniform,
        input: Input,
        main: crate::source_scene::MainView<'_>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        for page in pages.values().filter(|p| p.renderable() && p.fence_source) {
            for part in &page.fences {
                let mut kind = part.kind;
                if kind == 0 && input.street {
                    kind = 5;
                }
                if part.kind >= 6 && !input.detail {
                    continue;
                }
                if let Some(patch) = part.patch {
                    let [x,y]=input.photo_focus.unwrap_or([camera.eye[0] as f64, -f64::from(camera.eye[2])]);
                    let d = (x - patch[0])
                        .hypot(y - patch[1])
                        - patch[2];
                    if d >= 60. {
                        continue;
                    }
                }
                if !part.visible(camera.view_projection) {
                    continue;
                }
                // Hedge skin and leaf vertices move in their shaders.
                if kind<6 && main.hidden(part.bounds){
                    stats.omitted_street_part(u64::from(part.count)*u64::from(part.instances)/3);
                    continue;
                }
                pass.set_pipeline(&self.pipelines[SLOT[kind]]);
                pass.set_bind_group(1, &self.binds[kind], &[]);
                pass.set_vertex_buffer(0, part.vertices.slice(..));
                pass.draw(0..part.count, 0..part.instances);
                stats.mapped_fence_draws += 1;
                stats.mapped_fence_vertices += u64::from(part.count) * u64::from(part.instances);
                stats.triangles += u64::from(part.count) * u64::from(part.instances) / 3;
                if kind == 5 {
                    stats.close_fence_draws += 1;
                }
                if kind == 6 {
                    stats.hedge_skin_draws += 1;
                }
                if kind == 7 {
                    stats.hedge_leaf_draws += 1;
                }
            }
        }
    }
}
pub(crate) struct GpuPart {
    applied: usize,
    vertices: wgpu::Buffer,
    count: u32,
    instances: u32,
    kind: usize,
    bounds: [[f32; 3]; 2],
    patch: Option<[f64; 3]>,
}
impl GpuPart {
    pub fn bytes(&self) -> u64 {
        self.vertices.size()
    }
    fn visible(&self, m: [[f32; 4]; 4]) -> bool {
        sop_world::chunks::Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: self.bounds,
            double_sided: true,
            visibility: Default::default(),
            material: Default::default(),
            role: Default::default(),
        }
        .visible(m)
    }
}
impl crate::Renderer {
    pub fn mapped_fences_ready(&self) -> bool {
        self.mapped_fences.is_some()
    }
    pub fn mapped_fence_texture_bytes(&self) -> u64 {
        self.mapped_fences.as_ref().map_or(0, |p| p.texture_bytes)
    }
    pub fn mapped_fence_uniform_bytes(&self) -> u64 {
        self.mapped_fences.as_ref().map_or(0, |_| 48 + 8 * 16)
    }
    pub fn mapped_fence_parts(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| p.fences.len())
            .sum()
    }
    pub async fn prepare_mapped_fences(
        &mut self,
        source: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        ensure!(self.mapped_fences.is_none(), "fences already prepared");
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("fence actual atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("fence actual lighting")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        let l = self.device.limits();
        ensure!(
            [1, 2, 4, 8].contains(&samples)
                && l.max_texture_dimension_2d >= 1536
                && l.max_vertex_buffer_array_stride >= 88
                && l.max_vertex_attributes >= 7
                && l.max_bind_groups >= 4
                && l.max_bindings_per_bind_group >= 8
                && l.max_sampled_textures_per_shader_stage >= 5
                && l.max_samplers_per_shader_stage >= 4,
            "fence hardware capability"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let image=&source.chains[5].levels[0];
        let fence_picture=self.picture(&image.rgba,[image.width,image.height],true)?;
        let half_fence=fence_picture.quote.size!=[image.width,image.height];
        let mut fence_picture=Some(fence_picture);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let uniform = |bytes| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(bytes),
        };
        let entries = [
            uniform(48),
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            uniform(16),
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ]
        .into_iter()
        .enumerate()
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect::<Vec<_>>();
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source mapped fence materials"),
                entries: &entries,
            });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fence group2 empty"),
                entries: &[],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source fence layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source fence/hedge light and depth"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },self.shadow_quality());
        let frame = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source fence season/weather/sway"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut textures = Vec::new();
        let mut materials = Vec::new();
        let mut binds = Vec::new();
        let mut pipelines = Vec::new();
        ensure!(source.chains.len()==SLOT.len(),"complete Source fence AA recipe census");
        pipelines.try_reserve_exact(PIPELINE_COUNT)?;
        ensure!(pipelines.capacity()==PIPELINE_COUNT,"Source fence pipeline capacity invoice");
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        for (kind, chain) in source.chains.iter().enumerate() {
            let image = &chain.levels[0];
            let texture = if kind==5&&half_fence{fence_picture.take().expect("one authenticated fine-fence photograph").prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb)}else{
            if kind==5{fence_picture.take().expect("one unchanged fine-fence chain").full_chain();}
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("authentic fence/hedge atlas"),
                size: wgpu::Extent3d {
                    width: image.width,
                    height: image.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: chain.levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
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
            texture
            };
            let view = texture.create_view(&Default::default());
            let repeat_t = kind == 1 || kind == 6;
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: if kind == 7 {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                address_mode_v: if repeat_t {
                    wgpu::AddressMode::Repeat
                } else {
                    wgpu::AddressMode::ClampToEdge
                },
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: self.texture_filtering.authored(if kind == 1 {
                    1
                } else if matches!(kind, 5 | 6) {
                    8
                } else {
                    4
                }),
                ..Default::default()
            });
            let material = crate::buffer_upload::create(
                &self.device,
                "fence actual material",
                bytemuck::cast_slice(&[kind as u32, 0, 0, 0]),
                wgpu::BufferUsages::UNIFORM,
            )?;
            binds.push(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("retained fence material"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: frame.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: material.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&noise),
                    },
                ],
            }));
            textures.push(texture);
            materials.push(material);
        }
        use crate::antialiasing::street_variants;
        let base = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
        let skin = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32];
        let leaf = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x3,4=>Float32x3,5=>Float32x3,6=>Float32x3];
        let (compiled, workers) = street_variants::prepare::<PIPELINE_COUNT, _, _>(self, |slot| {
            let kind = DESIGN[slot];
            let attrs: &[wgpu::VertexAttribute] = match kind {
                7 => &leaf, 6 => &skin, _ => &base,
            };
                crate::sun_shadows::Pipeline::with_alpha_policy(&self.device,&wgpu::RenderPipelineDescriptor {
                        label: Some("Source fence view/hedge leaf pipeline"),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some(if kind == 7 {
                                "vs_leaf"
                            } else if kind == 6 {
                                "vs_skin"
                            } else {
                                "vs_base"
                            }),
                            compilation_options: Default::default(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: if kind == 7 {
                                    88
                                } else if kind == 6 {
                                    36
                                } else {
                                    32
                                },
                                step_mode: if kind==7 {wgpu::VertexStepMode::Instance}else{wgpu::VertexStepMode::Vertex},
                                attributes: attrs,
                            })],
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_fence"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: crate::source_scene::SCENE_FORMAT,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        primitive: wgpu::PrimitiveState {
                            cull_mode: if matches!(kind, 4 | 7) {
                                None
                            } else {
                                Some(wgpu::Face::Back)
                            },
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
                            alpha_to_coverage_enabled: kind == 5 && samples > 1,
                            ..Default::default()
                        },
                        multiview_mask: None,
                        cache: None,
                    },Some("fs_fence_shadow"),kind==5)
        }, street_variants::pop);
        pipelines.extend(compiled);
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "fence GPU preparation: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let texture_bytes=textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum();
        self.mapped_fences = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            pipelines,
            binds,
            frame: frame.into(),
            _textures: textures,
            _materials: materials,
            texture_bytes,
        });
        Ok(())
    }
    pub fn expect_tile_mapped_fences(
        &mut self,
        ticket: Ticket,
        bank: Option<&Prepared>,
    ) -> Result<()> {
        let bank = bank.filter(|_| self.mapped_fences.is_some());
        let page = self.pages.entry(ticket).or_insert(crate::pages::Page {
            #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
            #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
            primary_heads: [0;4], chunks: Vec::new(),
            stone:Vec::new(), close:None,
            land: Vec::new(),
            land_expected: None,
            land_source: false,
            fences: Vec::new(),
            fence_expected: None,
            fence_source: false,
            fence_identity: None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
            ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
        });
        ensure!(!page.ready, "fence expectation on committed page");
        let n = bank.map_or(0, Prepared::upload_parts);
        ensure!(
            page.fence_expected.is_none_or(|old| old == n),
            "fence page source changed"
        );
        ensure!(
            page.fence_identity
                .is_none_or(|old| bank.is_some_and(|b| old == b.identity())),
            "fence source owner changed during upload"
        );
        page.fence_identity = bank.map(Prepared::identity);
        if page.fences.capacity() < n {
            page.fences.try_reserve_exact(n - page.fences.len())?;
        }
        ensure!(
            page.fences.capacity() * std::mem::size_of::<GpuPart>()
                <= n * sop_world::mapped_fences::PAGE_PART_BYTES,
            "fence actual Page allocation reservation"
        );
        page.fence_expected = Some(n);
        page.fence_source = bank.is_some();
        Ok(())
    }
    pub fn upload_mapped_fence_part(
        &mut self,
        ticket: Ticket,
        bank: &Prepared,
        at: usize,
    ) -> Result<()> {
        let ready = self
            .mapped_fences
            .as_ref()
            .context("fence picture kit absent")?;
        ready.check(self)?;
        let page = self
            .pages
            .get(&ticket)
            .context("fence page expectation absent")?;
        ensure!(
            !page.ready
                && page.fence_source
                && page.fences.len() == at
                && page.fence_expected == Some(bank.upload_parts())
                && page.fence_identity == Some(bank.identity()),
            "fence upload order/source"
        );
        ensure!(
            bank.tile == ticket.tile && bank.is_live(),
            "fence actual retired/foreign World"
        );
        let part = bank.upload_part(at)?;
        let (kind, raw, count, instances, patch) = match &part {
            Part::Base(kind, v) => (
                *kind as usize,
                bytemuck::cast_slice(v),
                v.len() as u32,
                1,
                None,
            ),
            Part::Skin(p, v) => (
                6,
                bytemuck::cast_slice(v),
                v.len() as u32,
                1,
                Some([p.centre[0], p.centre[1], p.radius]),
            ),
            Part::Leaves(p, v) => (
                7,
                bytemuck::cast_slice(v),
                sop_world::mapped_fences::HEDGE_QUAD_INDICES.len() as u32,
                u32::try_from(v.len())?,
                Some([p.centre[0], p.centre[1], p.radius]),
            ),
        };
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let mut add = |p: [f32; 3], pad: f32| {
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(p[k] - pad);
                bounds[1][k] = bounds[1][k].max(p[k] + pad);
            }
        };
        match part {
            Part::Base(_, v) => {
                for p in v {
                    add(p.position, 0.)
                }
            }
            Part::Skin(_, v) => {
                for p in v {
                    add(p.position, 0.)
                }
            }
            Part::Leaves(_, v) => {
                for p in v {
                    add(p.centre, 1.5)
                }
            }
        };
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let vertices = crate::buffer_upload::create(
            &self.device,
            "Source fence/hedge geometry",
            raw,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        )?;
        self.poll_device_loss()?;
        self.pages.get_mut(&ticket).unwrap().fences.push(GpuPart {
            applied:0,
            vertices,
            count,
            instances,
            kind,
            bounds,
            patch,
        });
        Ok(())
    }
}

const _: () = assert!(std::mem::size_of::<GpuPart>() <= sop_world::mapped_fences::PAGE_PART_BYTES);
const _: () = assert!(
    std::mem::size_of::<(
        Vec<GpuPart>,
        Option<usize>,
        bool,
        Option<sop_world::mapped_fences::Identity>
    )>() <= sop_world::mapped_fences::PAGE_HEADER_BYTES
);
