//! Bounded Source smoke/flame/spark/chip/water pictures. CPU effects retain
//! their Source clock; GPU recovery only reuploads the same finite packets.
crate::antialiasing::visit::fields!(ReadyParticles; pipelines; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_world::models::fire_service::PreparedFire;
use std::{ops::Range, sync::Arc};
pub const CAPACITY: usize = 700 + 400 + 700 + 900 + 1536;
pub type Packet = [[f32; 4]; 4];
pub struct ReadyParticles {
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    storage: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipelines: [crate::antialiasing::Pipeline; 5],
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
    source_shaders::weather_billboard(include_str!("fire_particles.wgsl"))
}
#[test]
fn spark_width_and_chip_world_projection_validate() {
    use wgpu::naga::{front::wgsl, valid};
    let text = shader().unwrap();
    let module = wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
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
    pub fn fire_particles_gpu_bytes(&self)->u64{(CAPACITY*64)as u64}
    pub async fn prepare_fire_particles(&self, _source:&PreparedFire)->Result<ReadyParticles>{self.prepare_source_particles().await}
    /// Procedural Source effects depend on the actual Source scene/shader
    /// owner, not on unrelated engine, crew or aircraft geometry.
    pub async fn prepare_source_particles(&self)->Result<ReadyParticles>{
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
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source smoke fire water"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },self.shadow_quality());
        // All four blends use vs_puff/fs_puff.
        use crate::antialiasing::street_variants;
        let (pipelines, workers) = street_variants::prepare_blends(self, 4, |kind| {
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
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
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
                            blend: Some(if kind == 1 {
                                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
                            } else if kind == 2 {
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
        }, street_variants::pop);
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        for errors in workers {
            errors.await?;
        }
        if let Some(error) = validation.await.or(oom.await) {
            anyhow::bail!("Source fire puff GPU preparation: {error}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(ReadyParticles {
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
    pub fn install_source_particles(&mut self,ready:ReadyParticles)->Result<()>{ready.check(self)?;self.fire_particles=Some(ready);Ok(())}
    pub fn source_particles_ready(&self)->bool{self.fire_particles.as_ref().is_some_and(|p|p.check(self).is_ok())}
    pub fn update_source_particles(&mut self,input:&[Packet])->Result<()>{ensure!(self.source_particles_ready(),"actual Source puff owner");self.update_particle_rows(input)}
    pub fn install_fire_particles(&mut self,ready:ReadyParticles,_source:&PreparedFire)->Result<()>{self.install_source_particles(ready)}
    pub fn fire_particles_ready(&self,_source:&PreparedFire)->bool{self.source_particles_ready()}
    pub fn update_fire_particles(&mut self, source: &PreparedFire, input: &[Packet]) -> Result<()> {
        ensure!(
            self.fire_particles_ready(source) && input.len() <= CAPACITY,
            "fire puff actual owner/capacity"
        );
        self.update_particle_rows(input)
    }
    fn update_particle_rows(&mut self,input:&[Packet])->Result<()>{
        ensure!(input.len()<=CAPACITY,"Source puff actual capacity");
        let p = self.fire_particles.as_mut().unwrap();
        ensure!(p.sequence < u64::MAX, "fire puff sequence exhausted");
        // Exact equality to the last validated, stably grouped stream
        // also proves the finite kind domains and all draw ranges.
        if bytemuck::cast_slice::<_, u8>(input) == bytemuck::cast_slice::<_, u8>(&p.rows) {
            p.sequence += 1;
            return Ok(());
        }
        let mut counts=[0u32;5];
        let mut sorted=true;
        let mut last=0;
        for p in input {
            ensure!(
                p.iter().flatten().all(|v| v.is_finite())
                    && (0. ..=4.).contains(&p[2][3])
                    && p[2][3].fract() == 0.,
                "fire puff finite typed packet"
            );
            let kind=p[2][3] as usize;
            counts[kind]+=1;
            sorted &= last<=kind;
            last=kind;
        }
        p.rows.clear();
        // The host already submits complete sprite lists in kind order.
        // Preserve the stable grouping contract for independent callers.
        if sorted {
            p.rows.extend_from_slice(input);
        }
        let mut start=0;
        for (kind,count) in counts.into_iter().enumerate() {
            if !sorted && count>0 {
                p.rows.extend(input.iter().filter(|v|v[2][3]==kind as f32).copied());
            }
            p.ranges[kind]=start..start+count;
            start+=count;
        }
        if !p.rows.is_empty() {
            self.queue
                .write_buffer(&p.storage, 0, bytemuck::cast_slice(&p.rows));
        }
        p.sequence += 1;
        self.record_upload(std::mem::size_of_val(input) as u64, u64::from(!input.is_empty()));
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
