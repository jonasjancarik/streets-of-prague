//! Existing Source pass consumer for the authentic distant ridge photographs.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
pub mod assets;
pub mod policy;
mod tower;
pub const TOWER_BYTES:usize=tower::BYTES;
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    castle_horizon::{self as source, Placement},
};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use wgpu::util::DeviceExt;
pub const FRAME_BYTES: usize = 16*tower::ROWS;
pub const MIP_TEMPORARY_BYTES: usize = 8 * crate::building_plaster_mips::NO_FLIP_BYTES as usize;
pub const GPU_RETAINED: usize = source::GEOMETRY_BYTES + assets::GPU_BYTES as usize + FRAME_BYTES + tower::GPU;
pub const QUEUE_COLD: usize = source::GEOMETRY_BYTES + assets::BASE_BYTES + tower::GEOMETRY + tower::PIXELS;
pub const GPU_ALLOWANCE: usize = 2 * GPU_RETAINED + FRAME_BYTES + QUEUE_COLD + MIP_TEMPORARY_BYTES;
const _: () = assert!(
    source::GEOMETRY_BYTES == 466420 && GPU_RETAINED == 14447580 + tower::GPU + FRAME_BYTES - 144 && GPU_ALLOWANCE == 39847516 + 2*tower::GPU + 3*(FRAME_BYTES-144) + tower::GEOMETRY + tower::PIXELS + 96
);
pub const CPU_RETAINED: usize = size_of::<Ready>();
pub const CPU_COLD: usize = CPU_RETAINED + 3 * include_str!("castle.wgsl").len() + 64 * 1024;
pub const WGSL: &str = include_str!("castle.wgsl");
#[derive(Clone)]
pub struct MapBinding {
    map: Weak<MapIndex>,
    placement: Option<Placement>,
    tower: Option<tower::Matrix>,
}
impl MapBinding {
    pub fn prepare(index: &Arc<MapIndex>) -> Result<Self> {
        Ok(Self {
            map: Arc::downgrade(index),
            placement: Placement::for_map(index)?,
            tower: tower::placement(index)?,
        })
    }
}
struct Frame {
    binding: MapBinding,
    picture: policy::Picture,
    visible: [bool; 8],
    bytes: [[f32; 4]; tower::ROWS],
    dirty: bool,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    scene: Arc<()>,
    samples: u32,
    pipelines: [crate::antialiasing::Pipeline; 5],
    binds: [wgpu::BindGroup; 8],
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    textures: [wgpu::Texture; 8],
    tower_vertices: wgpu::Buffer,
    tower_indices: wgpu::Buffer,
    lamps: [[f32;4];18],
    views: [source::View; 8],
    frame: Mutex<Frame>,
}
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub map_current: bool,
    pub source_region: bool,
    pub origin: Option<[f64; 3]>,
    pub picture: policy::Picture,
    pub image_sizes: [[u32; 2]; 2],
    pub gpu_bytes: usize,
    pub pending: bool,
    pub caster: bool,
    pub mirrored: bool,
}
pub struct Input<'a> {
    pub index: &'a Arc<MapIndex>,
    pub camera: sop_core::Camera,
    pub extent: crate::source_scene::SourceExtent,
    pub street: bool,
    pub sky: crate::atmosphere::SourceSkyFrame,
    pub seconds: f64,
    pub weather:sop_core::weather::Conditions,
    pub elapsed:f64,
}
impl Ready {
    fn check(&self, r: &Renderer) -> Result<()> {
        let scene = r
            .source_scene
            .as_ref()
            .context("castle actual Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "castle current scene/device owner"
        );
        Ok(())
    }
    fn gpu_bytes(&self) -> usize {
        (self.vertices.size()
            + self.indices.size() + self.tower_vertices.size() + self.tower_indices.size()
            + self.uniform.size()
            + self
                .textures
                .iter()
                .map(crate::texture_resolution::rgba_texture_bytes)
                .sum::<u64>()) as usize
    }
    pub(crate) fn tower<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats, glow:bool) {
        let f=self.frame.lock().unwrap();
        if f.bytes[15][3]==0. || (!glow && stats.zizkov_near) {return;}
        let night=f.bytes[14][3];
        if glow && night<0.01{return;}
        if !glow || night>0.01 {
            let slot=if glow{3}else{2};
            pass.set_pipeline(&self.pipelines[slot]);
            pass.set_bind_group(1,&self.binds[slot],&[]);
            pass.set_vertex_buffer(0,self.tower_vertices.slice(..));
            pass.set_index_buffer(self.tower_indices.slice(..),wgpu::IndexFormat::Uint16);
            let start=u32::from(glow);
            pass.draw_indexed(0..tower::COUNT,0,start..start+1);
            stats.triangles+=u64::from(tower::COUNT)/3;
            if glow{stats.zizkov_light_draws+=1;}else{stats.zizkov_far_draws+=1;}
        }
        if !glow{return;}
        pass.set_pipeline(&self.pipelines[4]);
        for (tex,range,level) in [(7,0..18,night),(4,18..19,1.),(5,19..20,f.bytes[20][0]*0.8),(6,20..21,f.bytes[20][0]*0.55)] {
            if level<=0.01{continue;}
            pass.set_bind_group(1,&self.binds[tex],&[]);
            stats.triangles+=2*range.len() as u64;
            stats.zizkov_light_draws+=1;
            pass.draw(0..6,range);
        }
    }
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        let f = self.frame.lock().unwrap();
        if !f.picture.visible {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for lights in [false, true] {
            pass.set_pipeline(&self.pipelines[usize::from(lights)]);
            pass.set_bind_group(1, &self.binds[usize::from(lights)], &[]);
            for &i in &f.picture.selected {
                let opacity = if lights {
                    f.picture.lights[i]
                } else {
                    f.picture.day[i]
                };
                if opacity <= 0. || !f.visible[i] {
                    continue;
                }
                let v = self.views[i];
                pass.draw_indexed(v.first..v.first + v.count, v.base, 0..1);
                if lights {
                    stats.castle_light_draws += 1;
                } else {
                    stats.castle_view_draws += 1;
                }
                stats.triangles += u64::from(v.count) / 3;
            }
        }
    }
}
fn sphere_visible(v: source::View, at: Placement, camera: sop_core::Camera, aspect: f32) -> bool {
    let (c, s) = (at.turn.cos(), at.turn.sin());
    let q = v.centre.map(|x| x * 0.05);
    let centre = [
        at.at[0] + c * q[0] + s * q[2],
        at.at[1] + q[1],
        at.at[2] - s * q[0] + c * q[2],
    ];
    let radius = v.radius * 0.05;
    let (p, v) = camera.matrices(aspect);
    let m = (p * v).to_cols_array_2d();
    let row = |r: usize| std::array::from_fn::<_, 4, _>(|c| m[c][r]);
    let x = row(0);
    let y = row(1);
    let z = row(2);
    let w = row(3);
    let combine = |a: [f64; 4], b: [f64; 4], sign: f64| std::array::from_fn(|k| a[k] + sign * b[k]);
    let planes = [
        combine(w, x, 1.),
        combine(w, x, -1.),
        combine(w, y, 1.),
        combine(w, y, -1.),
        z,
        combine(w, z, -1.),
    ];
    planes.into_iter().all(|p| {
        p[0] * centre[0] + p[1] * centre[1] + p[2] * centre[2] + p[3]
            >= -radius * (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
    })
}
impl Renderer {
    pub async fn prepare_castle_horizon(
        &mut self,
        source: &assets::Prepared,
        binding: MapBinding,
    ) -> Result<()> {
        ensure!(
            self.castle_horizon.is_none(),
            "castle kit already installed"
        );
        let scene = self
            .source_scene
            .as_ref()
            .context("castle actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            self.shared_atmosphere.is_some()
                && scene.profile()
                    == crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost,
            "castle actual Source atmosphere"
        );
        let samples = scene.sample_count();
        let limits = self.device.limits();
        ensure!(
            limits.max_vertex_attributes >= 3
                && limits.max_inter_stage_shader_variables >= 2
                && limits.max_texture_dimension_2d >= 2048,
            "castle actual device limits"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        // GLTF image is exempt; only the genuine TextureLoader night map can be Half.
        let day_quote = self.image_quality().quote(
            [2048, 1024],
            crate::texture_resolution::Origin::ImageBitmap,
            true,
        )?;
        ensure!(
            day_quote.size == [2048, 1024] && source.pixels(0).len() == 2048 * 1024 * 4,
            "castle untouched full GLTF photograph"
        );
        let night = self.picture(source.pixels(1), [1024, 512], true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let photos = [
            crate::native_asphalt::image::prepare_image(
                self,
                source.pixels(0),
                2048,
                1024,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                4,
            ),
            night.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb),
        ];
        let mut photos=photos.into_iter();
        let textures: [wgpu::Texture;8]=std::array::from_fn(|i| {
            if let Some(photo)=photos.next(){return photo;}
            let [w,h]=tower::SIZES[i-2];
            crate::native_asphalt::image::prepare_image(self,&source.tower.images[i-2],w,h,wgpu::TextureFormat::Rgba8UnormSrgb,4)
        });
        let tower_vertices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
            label:Some("Žižkov packed GLB vertices"), contents:&source.tower.vertices, usage:wgpu::BufferUsages::VERTEX,
        });
        let tower_indices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
            label:Some("Žižkov GLB indices"), contents:&source.tower.indices, usage:wgpu::BufferUsages::INDEX,
        });
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Hradcany original quantized8 views"),
                contents: bytemuck::cast_slice(&source.geometry.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Hradcany original u16 triangle order"),
                contents: bytemuck::cast_slice(&source.geometry.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("castle and Žižkov picture"),
            size: FRAME_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("castle Basic photograph"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(FRAME_BYTES as u64),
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
        let binds = std::array::from_fn(|i| {
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("castle authored1 sampler remains unscaled"),
                address_mode_u: if i == 0 || i == 2 {
                    wgpu::AddressMode::Repeat
                } else {
                    wgpu::AddressMode::ClampToEdge
                },
                address_mode_v: if i == 0 || i == 2 {
                    wgpu::AddressMode::Repeat
                } else {
                    wgpu::AddressMode::ClampToEdge
                },
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            let view = textures[i].create_view(&Default::default());
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("castle day/night Basic photographs"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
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
            })
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("castle actual existing camera/pass"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create(&self.device,wgpu::ShaderModuleDescriptor {
                label: Some("Source CastleHorizon Basic/noFog"),
                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
            });
        let attributes = wgpu::vertex_attr_array![0=>Sint16x4,1=>Unorm16x2,2=>Uint32];
        let tower_attributes=wgpu::vertex_attr_array![0=>Snorm16x4,1=>Snorm8x4,2=>Unorm16x2];
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare(self, |i| {
            let buffers=[Some(wgpu::VertexBufferLayout {
                array_stride:16,step_mode:wgpu::VertexStepMode::Vertex,
                attributes:if i<2{&attributes}else{&tower_attributes},
            })];
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some(if i == 0 {
                        "castle Source ordered alpha"
                    } else {
                        "castle Source additive floodlights"
                    }),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(match i {0|1=>"vs_main",2|3=>"vs_tower",_=>"vs_glow"}),
                        compilation_options: Default::default(),
                        buffers: if i==4 { &[] }else{ &buffers },
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(match i {0=>"fs_day",1=>"fs_lights",2=>"fs_tower",_=>"fs_glow"}),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: Some(if i == 2 {wgpu::BlendState::REPLACE} else if i == 0 {
                                wgpu::BlendState::ALPHA_BLENDING
                            } else {
                                let component = wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::SrcAlpha,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                };
                                wgpu::BlendState {
                                    color: component,
                                    alpha: component,
                                }
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: matches!(i,2|3).then_some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(i==2),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: if i==3 {wgpu::DepthBiasState{constant:-8,slope_scale:-2.,clamp:0.}}else{Default::default()},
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
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "authentic castle photographs/geometry",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        ack?;
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "castle GPU preparation {validation:?} {oom:?}"
        );
        let ready = Ready {
            owner: self.lighting_owner.clone(),
            scene: scene.city_token().clone(),
            samples,
            pipelines,
            binds,
            vertices,
            indices,
            uniform,
            textures,
            tower_vertices,tower_indices,lamps:source.tower.lights,
            views: source.geometry.views,
            frame: Mutex::new(Frame {
                binding,
                picture: Default::default(),
                visible: [false; 8],
                bytes: [[0.; 4]; tower::ROWS],
                dirty: false,
            }),
        };
        ensure!(
            ready.gpu_bytes() <= GPU_RETAINED,
            "castle exact full/half GPU allocation exceeds prepaid bank"
        );
        self.castle_horizon = Some(ready);
        Ok(())
    }
    pub fn stage_castle_horizon(&self, input: Input<'_>) -> Result<()> {
        let bank = self
            .castle_horizon
            .as_ref()
            .context("castle Source kit pending")?;
        bank.check(self)?;
        let mut f = bank.frame.lock().unwrap();
        ensure!(
            f.binding.map.ptr_eq(&Arc::downgrade(input.index)),
            "castle actual accepted map binding"
        );
        let aspect = input.extent.aspect64();
        let picture = policy::picture(
            f.binding.placement,
            policy::Input {
                camera: input.camera,
                aspect,
                street: input.street,
                sky: input.sky,
                seconds: input.seconds,
            },
        )?;
        let mut bytes = [[0.; 4]; tower::ROWS];
        if let Some(at) = f.binding.placement {
            bytes[..4].copy_from_slice(&at.model);
            f.visible = [false; 8];
            for &i in &picture.selected {
                if picture.day[i] > 0. {
                    f.visible[i] = sphere_visible(bank.views[i], at, input.camera, aspect as f32);
                }
            }
        } else {
            f.visible = [false; 8];
        }
        let correction = if picture.visible && crate::atmosphere::skyline::enabled() {
            policy::telephoto_relief(input.camera.fov)
        } else {
            0.
        };
        bytes[4] = [picture.tint[0], picture.tint[1], picture.tint[2], correction];
        bytes[5..7].copy_from_slice(picture.day.as_chunks::<4>().0);
        bytes[7..9].copy_from_slice(picture.lights.as_chunks::<4>().0);
        if let Some(matrix)=f.binding.tower {tower::stage(&mut bytes,&input,matrix,&bank.lamps);}
        f.picture = picture;
        if f.bytes != bytes {
            f.bytes = bytes;
            f.dirty = true;
        }
        Ok(())
    }
    pub fn bind_castle_horizon_map(&self, binding: MapBinding) {
        if let Some(bank) = &self.castle_horizon {
            let mut f = bank.frame.lock().unwrap();
            f.binding = binding;
            f.bytes.fill([0.;4]);
            f.dirty=true;
            f.picture = Default::default();
            f.visible = [false; 8];
        }
    }
    pub fn castle_horizon_status(&self) -> Option<Status> {
        let b = self.castle_horizon.as_ref()?;
        let f = b.frame.lock().unwrap();
        Some(Status {
            ready: b.check(self).is_ok(),
            map_current: f.binding.map.strong_count() > 0,
            source_region: f.binding.placement.is_some(),
            origin: f.binding.placement.map(|p| p.at),
            picture: f.picture,
            image_sizes: std::array::from_fn(|i| [b.textures[i].width(), b.textures[i].height()]),
            gpu_bytes: b.gpu_bytes(),
            pending: f.dirty,
            caster: false,
            mirrored: false,
        })
    }
    pub(crate) fn flush_castle_horizon(&self) -> Result<(u64, u64)> {
        let Some(b) = &self.castle_horizon else {
            return Ok((0, 0));
        };
        b.check(self)?;
        let mut f = b.frame.lock().unwrap();
        if !f.dirty {
            return Ok((0, 0));
        }
        self.queue
            .write_buffer(&b.uniform, 0, bytemuck::cast_slice(&f.bytes));
        f.dirty = false;
        Ok((FRAME_BYTES as u64, 1))
    }
    pub(crate) fn retained_castle_buffer_bytes(&self) -> u64 {
        self.castle_horizon.as_ref().map_or(0, |b| {
            b.vertices.size() + b.indices.size() + b.uniform.size() + b.tower_vertices.size() + b.tower_indices.size()
        })
    }
    pub(crate) fn retained_castle_texture_bytes(&self) -> u64 {
        self.castle_horizon.as_ref().map_or(0, |b| {
            b.textures
                .iter()
                .map(crate::texture_resolution::rgba_texture_bytes)
                .sum()
        })
    }
}
