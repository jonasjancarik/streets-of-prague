//! Genuine Source LIGHT_FX cones and car-roof glints. No texture, actor,
//! blocker bank, terrain query or simulation clock; Source primary layer only.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
mod frame;
mod geometry;
use anyhow::{Context, Result, ensure};
pub use frame::{
    BEAMS, Emitter, GLINTS, LAMPS, Lamp, PACKET_HEAP_BYTES, Packet, ROOFS, Roof, SEARCHES,
};
use frame::{Picture, ROW_BYTES};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use wgpu::util::DeviceExt;
pub const FRAME_BYTES: u64 = 32;
pub const RETAINED_GPU_BYTES: u64 =
    geometry::GEOMETRY_BYTES as u64 + ROW_BYTES as u64 + FRAME_BYTES;
pub const QUEUE_BYTES: u64 = ROW_BYTES as u64 + FRAME_BYTES;
/// Actual current, private cold candidate and one complete staged upload.
pub const GPU_ALLOWANCE_BYTES: u64 = 2 * RETAINED_GPU_BYTES + QUEUE_BYTES;
pub const CPU_ALLOWANCE_BYTES:usize=size_of::<Ready>()+2*ROW_BYTES+geometry::GEOMETRY_BYTES+size_of::<geometry::Geometry>()+size_of::<sop_world::MapIndex>()+16+3*include_str!("light_fx/effects.wgsl").len();
#[derive(Clone,Copy)]
pub struct Input{pub camera:sop_core::Camera,pub extent:[u32;2],pub on:f64,pub murk:f64,pub enabled:bool}

const _: () = assert!(RETAINED_GPU_BYTES == 141880 && GPU_ALLOWANCE_BYTES == 415856);
pub fn shader() -> String {
    include_str!("light_fx/effects.wgsl").into()
}
struct Stage {
    current: Picture,
    next: Picture,
    map: Weak<sop_world::MapIndex>,
    epoch: Option<u32>,
    dirty: bool,
    sequence: u64,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    beams: wgpu::Buffer,
    glints: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipelines: [crate::antialiasing::Pipeline; 3],
    ranges: [std::ops::Range<u32>; 3],
    stage: Mutex<Stage>,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Status {
    pub beams: usize,
    pub searchlights: usize,
    pub glints: usize,
    pub sequence: u64,
    pub epoch: Option<u32>,
    pub gpu_bytes: u64,
    pub gpu_allowance_bytes: u64,
    pub cpu_allowance_bytes: usize,
    pub queued: bool,
}
impl Ready {
    fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && self.generation == r.source_generation
                && r.source_scene
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.scene, s.city_token())
                        && s.sample_count() == self.samples),
            "Source LightFx current renderer/scene"
        );
        r.device_loss.check_owner(&self.owner)
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        counts: [u32; 3],
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (kind, n) in counts.into_iter().enumerate() {
            if n == 0 {
                continue;
            }
            pass.set_pipeline(&self.pipelines[kind]);
            pass.set_vertex_buffer(
                1,
                if kind == 2 {
                    self.glints.slice(..)
                } else {
                    self.beams.slice(..)
                },
            );
            let range = if kind == 1 {
                counts[0]..counts[0] + n
            } else {
                0..n
            };
            pass.draw_indexed(self.ranges[kind].clone(), 0, range);
            stats.light_fx_draws += 1;
            stats.triangles +=
                u64::from(self.ranges[kind].end - self.ranges[kind].start) * u64::from(n) / 3;
        }
        stats.light_fx_beams += u64::from(counts[0]);
        stats.light_fx_searchlights += u64::from(counts[1]);
        stats.light_fx_glints += u64::from(counts[2]);
    }
}
impl crate::Renderer {
    pub async fn prepare_light_fx(&mut self, samples: u32) -> Result<()> {
        ensure!(self.light_fx.is_none(), "Source LightFx already installed");
        let source = self
            .source_scene
            .as_ref()
            .context("Source LightFx scene missing")?;
        self.check_source_owner(source)?;
        ensure!(
            source.sample_count() == samples,
            "Source LightFx sample owner"
        );
        let l = self.device.limits();
        ensure!(
            l.max_vertex_attributes >= 10
                && l.max_vertex_buffers >= 2
                && l.max_vertex_buffer_array_stride >= 112
                && l.max_inter_stage_shader_variables >= 7
                && l.max_uniform_buffers_per_shader_stage >= 2
                && l.max_bind_groups >= 2
                && l.max_buffer_size >= GLINTS as u64 * 80,
            "Source LightFx hardware"
        );
        let geometry = geometry::Geometry::new()?;
        let current = Picture::new()?;
        let next = Picture::new()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source LightFx exact cylinders/plane"),
                contents: bytemuck::cast_slice(&geometry.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source LightFx exact constructor order"),
                contents: bytemuck::cast_slice(&geometry.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let buffer = |label, size| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let beams = buffer(
            "Source320 beams and2 searchlights",
            ((BEAMS + SEARCHES) * 112) as u64,
        );
        let glints = buffer("Source1200 car-roof glints", (GLINTS * 80) as u64);
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source LightFx existing night/murk"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source LightFx private frame"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(FRAME_BYTES),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source LightFx frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source LightFx primary-only"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create(&self.device,wgpu::ShaderModuleDescriptor {
                label: Some("Source LightFx beams/search/glints"),
                source: wgpu::ShaderSource::Wgsl(shader().into()),
            });
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
        let pose = wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4,9=>Float32x4];
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare(self, |kind| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source LightFx additive order6"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(if kind == 2 { "vs_glint" } else { "vs_beam" }),
                        compilation_options: Default::default(),
                        buffers: &[
                            Some(wgpu::VertexBufferLayout {
                                array_stride: 32,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &attrs,
                            }),
                            Some(wgpu::VertexBufferLayout {
                                array_stride: if kind == 2 { 80 } else { 112 },
                                step_mode: wgpu::VertexStepMode::Instance,
                                attributes: if kind == 2 { &pose[..5] } else { &pose },
                            }),
                        ],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(["fs_beam", "fs_search", "fs_glint"][kind]),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::Zero,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: match kind {
                            1 => Some(wgpu::Face::Front),
                            2 => Some(wgpu::Face::Back),
                            _ => None,
                        },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: if kind == 2 {
                            wgpu::DepthBiasState {
                                constant: -12,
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
        }, street_variants::pop);
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        let waited = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "Source LightFx cold acknowledgement",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        if let Err(error) = waited {
            self.device.destroy();
            return Err(error);
        }
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source LightFx GPU preparation {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.light_fx = Some(Ready {
            owner: self.lighting_owner.clone(),
            scene: source.city_token().clone(),
            generation: self.source_generation,
            samples,
            vertices,
            indices,
            beams,
            glints,
            uniform,
            bind,
            pipelines,
            ranges: geometry.ranges,
            stage: Mutex::new(Stage {
                current,
                next,
                map: Weak::new(),
                epoch: None,
                dirty: false,
                sequence: 0,
            }),
        });
        Ok(())
    }
    pub fn stage_light_fx(&self,map:&Arc<sop_world::MapIndex>,epoch:u32,packet:&Packet,input:Input)->Result<()>{
        let Input{camera,extent,on,murk,enabled}=input;
        let ready = self
            .light_fx
            .as_ref()
            .context("Source LightFx bank unavailable")?;
        ready.check(self)?;
        ensure!(extent.into_iter().all(|n| n > 0), "Source LightFx extent");
        let mut s = ready.stage.lock().unwrap();
        let weak = Arc::downgrade(map);
        ensure!(
            s.epoch
                .is_none_or(|old| epoch > old || (old == epoch && s.map.ptr_eq(&weak))),
            "Source LightFx map/epoch retired"
        );
        let sequence = s
            .sequence
            .checked_add(1)
            .context("Source LightFx frame exhausted")?;
        s.next.prepare(
            packet,
            camera,
            extent[0] as f32 / extent[1] as f32,
            on,
            murk,
            enabled,
        )?;
        let Stage { current, next, .. } = &mut *s;
        std::mem::swap(current, next);
        s.map = weak;
        s.epoch = Some(epoch);
        s.dirty = true;
        s.sequence = sequence;
        Ok(())
    }
    pub(crate) fn flush_light_fx(
        &self,
        camera: &crate::CameraUniform,
        lamps: bool,
    ) -> Result<([u32; 3], u64, u64)> {
        let Some(r) = &self.light_fx else {
            return Ok(([0; 3], 0, 0));
        };
        r.check(self)?;
        let mut s = r.stage.lock().unwrap();
        if !lamps || s.current.camera.is_none() {
            return Ok(([0; 3], 0, 0));
        }
        ensure!(s.current.camera.is_some_and(|c|c.view_projection==camera.view_projection&&c.eye==camera.eye),"Source LightFx frame/camera mismatch");
        let counts = [
            (s.current.beams.len() - s.current.searches) as u32,
            s.current.searches as u32,
            s.current.glints.len() as u32,
        ];
        if !s.dirty {
            return Ok((counts, 0, 0));
        }
        let mut bytes = FRAME_BYTES;
        let mut calls = 1;
        self.queue
            .write_buffer(&r.uniform, 0, bytemuck::cast_slice(&s.current.uniform));
        if !s.current.beams.is_empty() {
            self.queue
                .write_buffer(&r.beams, 0, bytemuck::cast_slice(&s.current.beams));
            bytes += (s.current.beams.len() * 112) as u64;
            calls += 1;
        }
        if !s.current.glints.is_empty() {
            self.queue
                .write_buffer(&r.glints, 0, bytemuck::cast_slice(&s.current.glints));
            bytes += (s.current.glints.len() * 80) as u64;
            calls += 1;
        }
        s.dirty = false;
        Ok((counts, bytes, calls))
    }
    /// No beams or glints until the next ones are staged.
    pub fn clear_light_fx_scene(&self) {
        if let Some(r) = &self.light_fx {
            let mut s = r.stage.lock().unwrap();
            s.current.beams.clear();
            s.current.glints.clear();
            s.current.searches = 0;
            s.current.camera = None;
            s.next.beams.clear();
            s.next.glints.clear();
            s.next.searches = 0;
            s.map = Weak::new();
            s.epoch = None;
            s.dirty = false;
        }
    }
    pub fn light_fx_ready(&self) -> bool {
        self.light_fx
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok())
    }
    pub fn light_fx_status(&self) -> Option<Status> {
        self.light_fx.as_ref().map(|r| {
            let s = r.stage.lock().unwrap();
            Status {
                beams: s.current.beams.len() - s.current.searches,
                searchlights: s.current.searches,
                glints: s.current.glints.len(),
                sequence: s.sequence,
                epoch: s.epoch,
                gpu_bytes: RETAINED_GPU_BYTES,
                gpu_allowance_bytes: GPU_ALLOWANCE_BYTES,
                cpu_allowance_bytes: CPU_ALLOWANCE_BYTES,
                queued: s.dirty,
            }
        })
    }
    pub(crate) fn retained_light_fx_buffer_bytes(&self) -> u64 {
        self.light_fx.as_ref().map_or(0, |_| RETAINED_GPU_BYTES)
    }
}
