//! Authored Source helmet/nozzle, sharing the firefighter's actual palette.
//! Full City IDs authorize draw packets; this owns no animation or person.
crate::antialiasing::visit::fields!(ReadyGear; pipeline; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
use sop_world::models::{
    ModelIdentity,
    fire_service::{GearKind, PreparedFire},
};
use std::{mem::size_of, ops::Range, sync::Arc};
pub const CAPACITY: usize = 1024;
/// Exact Source (ENGINES+2)*CREW*6 standing hose draw envelope.
pub const HOSES: usize = 72;
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    pub helmet: [[f64; 4]; 4],
    pub nozzle: [[f64; 4]; 4],
    pub show_nozzle: bool,
}
pub struct ReadyGear {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: [wgpu::Buffer; 3],
    poses: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipeline: crate::sun_shadows::Pipeline,
    rows: Vec<[[f32; 4]; 4]>,
    ids: Vec<u64>,
    nozzles: Vec<u64>,
    scratch: Vec<u64>,
    ranges: [Range<u32>; 3],
    counts: [u32; 3],
    buffers: u64,
    sequence: u64,
}
#[derive(serde::Serialize)]
pub struct Status<'a> {
    pub ids: &'a [u64],
    pub nozzles: &'a [u64],
    pub buffers: u64,
    pub cpu: usize,
    pub sequence: u64,
    pub hoses: u32,
}
impl ReadyGear {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r.source_scene.as_ref().context("fire gear Source scene")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "fire gear device/scene owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.rows.is_empty() {
            return;
        }
        p.set_pipeline(&self.pipeline);
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_bind_group(3, shared, &[]);
        for i in 0..3 {
            if self.ranges[i].is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, self.vertices[i].slice(..));
            p.draw(0..self.counts[i], self.ranges[i].clone());
            stats.actor_draws += 1;
            stats.triangles += u64::from(self.counts[i] / 3)
                * u64::from(self.ranges[i].end - self.ranges[i].start);
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.rows.is_empty() {
            return;
        }
        p.set_pipeline(self.pipeline.depth_ref());
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_bind_group(3, shared, &[]);
        for i in 0..3 {
            if self.ranges[i].is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, self.vertices[i].slice(..));
            p.draw(0..self.counts[i], self.ranges[i].clone());
            stats.actor_draws += 1;
            stats.triangles += u64::from(self.counts[i] / 3)
                * u64::from(self.ranges[i].end - self.ranges[i].start);
        }
    }
}
pub fn shader() -> Result<String> {
    let s = source_shaders::atmosphere_shader(Family::World)?;
    let at = s
        .find("@vertex fn vs_main")
        .context("Source gear shader seam")?;
    Ok(format!("{}\n{}", &s[..at], include_str!("fire_gear.wgsl")))
}
impl Renderer {
    pub fn fire_gear_gpu_bytes(&self,source:&PreparedFire)->u64{(source.gear_vertices(GearKind::Helmet).len()+source.gear_vertices(GearKind::Nozzle).len()+8*6*size_of::<[f32;9]>()+(CAPACITY*2+HOSES)*64)as u64}
    pub fn fire_gear_queue_bytes(&self)->u64{((CAPACITY*2+HOSES)*64)as u64}
    pub async fn prepare_fire_gear(&self, source: &PreparedFire) -> Result<ReadyGear> {
        let scene = self
            .source_scene
            .as_ref()
            .context("fire gear actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "fire gear coherent Source profile"
        );
        let counts = [
            source.gear_vertices(GearKind::Helmet).len() / 36,
            source.gear_vertices(GearKind::Nozzle).len() / 36,
            48,
        ];
        let bytes = counts.iter().sum::<usize>() * 36 + (CAPACITY * 2 + HOSES) * 64;
        ensure!(
            bytes <= 2 * 1024 * 1024
                && ((CAPACITY * 2 + HOSES) * 64) as u64
                    <= self.device.limits().max_storage_buffer_binding_size,
            "fire equipment actual GPU invoice"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut vertex_buffers = [GearKind::Helmet, GearKind::Nozzle]
            .map(|g| {
                crate::buffer_upload::create(
                    &self.device,
                    "actual Source responder gear",
                    source.gear_vertices(g),
                    wgpu::BufferUsages::VERTEX,
                )
            })
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let hose = hose_vertices();
        vertex_buffers.push(crate::buffer_upload::create(
            &self.device,
            "Source eight-sided 0.029m open hose",
            bytemuck::cast_slice(&hose),
            wgpu::BufferUsages::VERTEX,
        )?);
        let vertices = vertex_buffers
            .try_into()
            .map_err(|_| anyhow::anyhow!("three Source fire equipment meshes"))?;
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("same palette fire equipment poses"),
            size: ((CAPACITY * 2 + HOSES) * 64) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source equipment poses"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            ((CAPACITY * 2 + HOSES) * 64) as u64,
                        ),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source equipment poses"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("equipment empty"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("equipment empty"),
            layout: &empty_layout,
            entries: &[],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("equipment Source atmosphere")?
            .layout;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("fire equipment Source"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("actual Source fire equipment"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },self.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        let pipeline = crate::sun_shadows::Pipeline::new(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source fire gear"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_gear"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 36,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTR,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_gear"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SCENE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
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
                    count: scene.sample_count(),
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            });
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("fire equipment GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(ReadyGear {
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            poses,
            bind,
            empty,
            pipeline,
            rows: Vec::with_capacity(CAPACITY * 2 + HOSES),
            ids: Vec::with_capacity(CAPACITY),
            nozzles: Vec::with_capacity(CAPACITY),
            scratch: Vec::with_capacity(CAPACITY),
            ranges: [0..0, 0..0, 0..0],
            counts: counts.map(|n| n as u32),
            buffers: bytes as u64,
            sequence: 0,
        })
    }
    pub fn install_fire_gear(&mut self, ready: ReadyGear, source: &PreparedFire) -> Result<()> {
        ready.check(self)?;
        ensure!(
            source.owns(&ready.asset),
            "fire equipment install Source owner"
        );
        self.fire_gear = Some(ready);
        Ok(())
    }
    pub fn fire_gear_ready(&self, source: &PreparedFire) -> bool {
        self.fire_gear
            .as_ref()
            .is_some_and(|p| p.check(self).is_ok() && source.owns(&p.asset))
    }
    pub fn update_fire_gear(&mut self, source: &PreparedFire, input: &[Instance]) -> Result<()> {
        ensure!(
            self.fire_gear_ready(source) && input.len() <= CAPACITY,
            "fire equipment actual owner/capacity"
        );
        let p = self.fire_gear.as_mut().unwrap();
        p.scratch.clear();
        for i in input {
            for m in [i.helmet, i.nozzle] {
                let m = glam::DMat4::from_cols_array_2d(&m);
                ensure!(
                    m.is_finite() && m.determinant().abs() > 1e-12,
                    "actual equipment finite nonsingular pose"
                );
            }
            p.scratch.push(i.id.encoded());
        }
        p.scratch.sort_unstable_by_key(|id| *id as u32);
        ensure!(
            p.scratch.windows(2).all(|w| w[0] as u32 != w[1] as u32) && p.sequence < u64::MAX,
            "equipment duplicate fullID slot/sequence"
        );
        p.rows.clear();
        p.ids.clear();
        p.nozzles.clear();
        for i in input {
            p.rows.push(i.helmet.map(|c| c.map(|v| v as f32)));
            p.ids.push(i.id.encoded());
        }
        p.ranges[0] = 0..p.rows.len() as u32;
        for i in input.iter().filter(|i| i.show_nozzle) {
            p.rows.push(i.nozzle.map(|c| c.map(|v| v as f32)));
            p.nozzles.push(i.id.encoded());
        }
        p.ranges[1] = p.ranges[0].end..p.rows.len() as u32;
        p.ranges[2] = p.ranges[1].end..p.ranges[1].end;
        if !p.rows.is_empty() {
            self.queue
                .write_buffer(&p.poses, 0, bytemuck::cast_slice(&p.rows));
        }
        p.sequence += 1;
        Ok(())
    }
    pub fn update_fire_hoses(
        &mut self,
        source: &PreparedFire,
        input: &[[[f64; 4]; 4]],
    ) -> Result<()> {
        ensure!(
            self.fire_gear_ready(source) && input.len() <= HOSES,
            "Source hose owner/capacity"
        );
        for m in input {
            let m = glam::DMat4::from_cols_array_2d(m);
            ensure!(
                m.is_finite() && m.determinant().abs() > 1e-12,
                "Source hose actual finite pose"
            );
        }
        let p = self.fire_gear.as_mut().unwrap();
        p.rows.truncate(p.ranges[1].end as usize);
        p.rows
            .extend(input.iter().map(|m| m.map(|c| c.map(|v| v as f32))));
        p.ranges[2] = p.ranges[1].end..p.rows.len() as u32;
        if !input.is_empty() {
            self.queue.write_buffer(
                &p.poses,
                u64::from(p.ranges[2].start) * 64,
                bytemuck::cast_slice(&p.rows[p.ranges[2].start as usize..]),
            );
        }
        Ok(())
    }
    pub fn clear_fire_gear(&mut self) {
        if let Some(p) = &mut self.fire_gear {
            p.rows.clear();
            p.ids.clear();
            p.nozzles.clear();
            p.ranges.fill(0..0);
        }
    }
    pub fn fire_gear_status(&self) -> Option<Status<'_>> {
        self.fire_gear.as_ref().map(|p| Status {
            ids: &p.ids,
            nozzles: &p.nozzles,
            buffers: p.buffers,
            cpu: size_of::<ReadyGear>()
                + p.rows.capacity() * 64
                + (p.ids.capacity() + p.nozzles.capacity() + p.scratch.capacity()) * 8,
            sequence: p.sequence,
            hoses: p.ranges[2].end - p.ranges[2].start,
        })
    }
}

/// Exact CylinderGeometry(0.029,0.029,1,8,1,true).rotateX(PI/2)
/// side triangles, with Source #605953 converted to linear vertex colour.
fn hose_vertices() -> Vec<[f32; 9]> {
    let rgb = [0x60u8, 0x59, 0x53].map(|v| {
        let v = f64::from(v) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut rows = Vec::with_capacity(48);
    for i in 0..8 {
        let a = i as f64 * std::f64::consts::TAU / 8.;
        let b = (i + 1) as f64 * std::f64::consts::TAU / 8.;
        let point = |theta: f64, z: f64| {
            [
                theta.sin() * 0.029,
                -theta.cos() * 0.029,
                z,
                theta.sin(),
                -theta.cos(),
                0.,
                rgb[0],
                rgb[1],
                rgb[2],
            ]
            .map(|v| v as f32)
        };
        rows.extend([
            point(a, 0.5),
            point(a, -0.5),
            point(b, 0.5),
            point(a, -0.5),
            point(b, -0.5),
            point(b, 0.5),
        ]);
    }
    rows
}
