//! Bounded Source smoke/flame/spark/chip/water pictures. CPU effects retain
//! their Source clock; GPU recovery only reuploads the same finite packets.
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{ModelIdentity, fire_service::PreparedFire,police_air::PreparedPoliceAir};
use std::{ops::Range, sync::Arc};
pub const CAPACITY: usize = 700 + 400 + 700 + 900 + 1536;
pub type Packet = [[f32; 4]; 4];
pub struct ReadyParticles {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    storage: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipelines: [wgpu::RenderPipeline; 5],
    rows: Vec<Packet>,
    ranges: [Range<u32>; 5],
    sequence: u64,
}
#[derive(serde::Serialize)]
pub struct Status {
    pub count: usize,
    pub buffers: u64,
    pub cpu: usize,
    pub sequence: u64,
}
pub fn shader() -> Result<String> {
    let s = source_shaders::atmosphere_shader(Family::World)?;
    let at = s
        .find("@vertex fn vs_main")
        .context("Source puff shader seam")?;
    Ok(format!(
        "{}\n{}",
        &s[..at],
        include_str!("fire_particles.wgsl")
    ))
}
impl ReadyParticles {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r.source_scene.as_ref().context("fire puff Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "fire puff device/Source scene owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.rows.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, shared, &[]);
        // Source chips write depth, then smoke, additive glows/sparks; water is in
        // the smoke range with its authored pale tint and short ballistic life.
        for kind in [3, 0, 1, 2, 4] {
            let range = self.ranges[kind].clone();
            if range.is_empty() {
                continue;
            }
            pass.set_pipeline(&self.pipelines[kind]);
            pass.draw(0..6, range.clone());
            stats.fire_particle_instances += u64::from(range.end - range.start);
            stats.triangles += u64::from(range.end - range.start) * 2;
        }
    }
}
impl Renderer {
    pub async fn prepare_fire_particles(&self, source: &PreparedFire) -> Result<ReadyParticles> {
        self.prepare_particle_owner(source.identity()).await
    }
    /// Same procedural Source puff bank. Aircraft-only profiles authenticate
    /// their genuine aircraft owner without loading unrelated engine/crew data.
    pub async fn prepare_air_particles(&self,source:&PreparedPoliceAir)->Result<ReadyParticles>{self.prepare_particle_owner(source.identity()).await}
    async fn prepare_particle_owner(&self,asset:ModelIdentity)->Result<ReadyParticles>{
        let scene = self
            .source_scene
            .as_ref()
            .context("fire puff actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "fire puff Source profile"
        );
        let bytes = CAPACITY * std::mem::size_of::<Packet>();
        ensure!(
            bytes <= 2 * 1024 * 1024
                && bytes as u64 <= self.device.limits().max_storage_buffer_binding_size,
            "fire puff GPU reservation"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let storage = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source fire particles"),
            size: bytes as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source puff packets"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(bytes as u64),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source puff packets"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: storage.as_entire_binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("puff empty"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("puff empty"),
            layout: &empty_layout,
            entries: &[],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("puff Source atmosphere")?
            .layout;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source puff"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Source smoke fire water"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            });
        let pipelines = std::array::from_fn(|kind| {
            let additive = wgpu::BlendState {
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
            };
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Source puff kind"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_puff"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_puff"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: Some(if kind == 1 || kind == 2 {
                                additive
                            } else {
                                wgpu::BlendState::ALPHA_BLENDING
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(kind == 3),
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
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        if let Some(error) = validation.await.or(oom.await) {
            anyhow::bail!("Source fire puff GPU preparation: {error}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(ReadyParticles {
            asset,
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            storage,
            bind,
            empty,
            pipelines,
            rows: Vec::with_capacity(CAPACITY),
            ranges: std::array::from_fn(|_| 0..0),
            sequence: 0,
        })
    }
    pub fn install_fire_particles(
        &mut self,
        ready: ReadyParticles,
        source: &PreparedFire,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "fire puff actual model owner");
        self.fire_particles = Some(ready);
        Ok(())
    }
    pub fn fire_particles_ready(&self, source: &PreparedFire) -> bool {
        self.fire_particles
            .as_ref()
            .is_some_and(|p| p.check(self).is_ok() && source.owns(&p.asset))
    }
    pub fn install_air_particles(&mut self,ready:ReadyParticles,source:&PreparedPoliceAir)->Result<()>{
        ready.check(self)?;ensure!(source.owns(&ready.asset),"air puff actual source owner");self.fire_particles=Some(ready);Ok(())
    }
    pub fn air_particles_ready(&self,source:&PreparedPoliceAir)->bool{self.fire_particles.as_ref().is_some_and(|p|p.check(self).is_ok()&&source.owns(&p.asset))}
    pub fn update_air_particles(&mut self,source:&PreparedPoliceAir,input:&[Packet])->Result<()>{
        ensure!(self.air_particles_ready(source),"air puff actual owner");self.update_particle_rows(input)
    }
    pub fn update_fire_particles(&mut self, source: &PreparedFire, input: &[Packet]) -> Result<()> {
        ensure!(
            self.fire_particles_ready(source) && input.len() <= CAPACITY,
            "fire puff actual owner/capacity"
        );
        self.update_particle_rows(input)
    }
    fn update_particle_rows(&mut self,input:&[Packet])->Result<()>{
        ensure!(input.len()<=CAPACITY,"Source puff actual capacity");
        for p in input {
            ensure!(
                p.iter().flatten().all(|v| v.is_finite())
                    && (0. ..=4.).contains(&p[2][3])
                    && p[2][3].fract() == 0.,
                "fire puff finite typed packet"
            );
        }
        let p = self.fire_particles.as_mut().unwrap();
        ensure!(p.sequence < u64::MAX, "fire puff sequence exhausted");
        p.rows.clear();
        for kind in 0..5 {
            let start = p.rows.len() as u32;
            p.rows
                .extend(input.iter().filter(|v| v[2][3] == kind as f32).copied());
            p.ranges[kind] = start..p.rows.len() as u32;
        }
        if !p.rows.is_empty() {
            self.queue
                .write_buffer(&p.storage, 0, bytemuck::cast_slice(&p.rows));
        }
        p.sequence += 1;
        Ok(())
    }
    pub fn fire_particle_status(&self) -> Option<Status> {
        self.fire_particles.as_ref().map(|p| Status {
            count: p.rows.len(),
            buffers: (CAPACITY * 64) as u64,
            cpu: std::mem::size_of::<ReadyParticles>() + p.rows.capacity() * 64,
            sequence: p.sequence,
        })
    }
    pub fn clear_fire_particles(&mut self) {
        if let Some(p) = &mut self.fire_particles {
            p.rows.clear();
            p.ranges.fill(0..0);
        }
    }
}
