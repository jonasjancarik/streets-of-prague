//! Source crowd canopies and actual rig-held canopies share one retained mesh.
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_core::city_identity::CityActorId;
use sop_world::{MapIndex, models::umbrellas as source};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
};
pub const MAX_CAPACITY: usize = sop_core::crowd::population::PEOPLE
    * sop_core::crowd::population::MAX_FACTOR
    + sop_core::crowd::population::EXTRA_PICTURES;
pub const GPU_ALLOWANCE_BYTES: u64 = (MAX_CAPACITY * 80 * 3 + source::GEOMETRY_BYTES) as u64;
pub const CPU_ALLOWANCE_BYTES: usize = size_of::<Option<Ready>>()
    + MAX_CAPACITY * 88
    + source::GEOMETRY_BYTES
    + 64 * 1024
    + size_of::<MapIndex>()
    + 16;
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub matrix: [[f32; 4]; 4],
    pub colour: [f32; 4],
}
const _: () = assert!(size_of::<Instance>() == 80);
#[derive(Clone, Copy)]
pub struct Row {
    pub id: CityActorId,
    pub serial: u64,
    pub instance: Instance,
}
struct Upload {
    data: Vec<Instance>,
    ids: Vec<u64>,
    map: Weak<MapIndex>,
    epoch: u32,
    token: u64,
    flushed: u64,
    slot: usize,
    rig_start: u32,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    capacity: usize,
    geometry: wgpu::Buffer,
    instances: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    pipeline: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    upload: Mutex<Upload>,
}
fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s
        .find("struct Camera")
        .context("umbrella Source atmosphere prefix")?;
    let mut result = String::new();
    result.try_reserve_exact(at + CODE.len() + 1)?;
    result.push_str(&s[..at]);
    result.push(char::from(10));
    result.push_str(CODE);
    ensure!(
        s.capacity() + result.capacity() <= 64 * 1024,
        "umbrella bounded shared shader assembly"
    );
    Ok(result)
}
const CODE: &str = r#"
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0)var<uniform> camera:Camera;
struct Instance{matrix:mat4x4<f32>,colour:vec4<f32>};
@group(1) @binding(0)var<storage,read> instances:array<Instance>;
struct Out{@builtin(position)clip:vec4<f32>,@location(0)world:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)depth:f32};
@vertex fn vs_umbrella(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@builtin(instance_index)i:u32)->Out{let a=instances[i];let w=a.matrix*vec4(p,1.);var o:Out;o.clip=camera.view_projection*w;o.depth=o.clip.w;o.world=w.xyz;o.normal=mat3x3(a.matrix[0].xyz,a.matrix[1].xyz,a.matrix[2].xyz)*n;o.colour=c*a.colour.rgb;return o;}
@fragment fn fs_umbrella(i:Out,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{let n=normalize(i.normal)*select(-1.,1.,front);return source_apply_fog(vec4(source_lambert(i.colour,n,i.world),1.),i.depth);}
"#;
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub capacity: usize,
    pub count: usize,
    pub held_casters: usize,
    pub epoch: u32,
    pub token: u64,
    pub flushed: u64,
    pub current_owner: bool,
    pub gpu_retained: u64,
    pub gpu_allowance: u64,
    pub cpu_allowance: usize,
}
impl Renderer {
    pub async fn prepare_umbrellas(&mut self, capacity: usize, samples: u32) -> Result<()> {
        ensure!(
            self.umbrellas.is_none() && capacity > 0 && capacity <= MAX_CAPACITY,
            "Source umbrella funded capacity"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("umbrella actual atmosphere")?;
        let geometry = source::geometry()?;
        let code = shader()?;
        let mut data = Vec::new();
        data.try_reserve_exact(capacity)?;
        let mut ids = Vec::new();
        ids.try_reserve_exact(capacity)?;
        ensure!(
            data.capacity() == capacity && ids.capacity() == capacity,
            "umbrella exact instance/identity allocation"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = crate::buffer_upload::create(
            &self.device,
            "Source eight-panel umbrella and stick",
            bytemuck::cast_slice(&geometry),
            wgpu::BufferUsages::VERTEX,
        )?;
        let instances = std::array::from_fn(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source umbrellas current/candidate instances"),
                size: (capacity * 80) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source umbrella matrix/linear palette"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(80),
                    },
                    count: None,
                }],
            });
        let binds = std::array::from_fn(|i| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source umbrella current/candidate"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: instances[i].as_entire_binding(),
                }],
            })
        });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("umbrella empty2"),
                entries: &[],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source lamp-pole Lambert umbrella, unworn"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source double-sided umbrella"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        let pipeline = |shadow| {
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(if shadow {
                        "Source rig-held umbrella caster"
                    } else {
                        "Source crowd/rig umbrella"
                    }),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_umbrella"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 36,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTR,
                        })],
                    },
                    fragment: if shadow {
                        None
                    } else {
                        Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_umbrella"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: crate::source_scene::SCENE_FORMAT,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        })
                    },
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
                        count: if shadow { 1 } else { samples },
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        };
        let ready = Ready {
            owner: self.lighting_owner.clone(),
            capacity,
            geometry: vertices,
            instances,
            binds,
            pipeline: pipeline(false),
            shadow: pipeline(true),
            upload: Mutex::new(Upload {
                data,
                ids,
                map: Weak::new(),
                epoch: 0,
                token: 0,
                flushed: 0,
                slot: 0,
                rig_start: 0,
            }),
        };
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source umbrella GPU prepare: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.umbrellas = Some(ready);
        Ok(())
    }
    pub fn stage_umbrellas(
        &self,
        epoch: u32,
        map: &Arc<MapIndex>,
        rows: &[Row],
        rig_start: u32,
    ) -> Result<()> {
        let bank = self
            .umbrellas
            .as_ref()
            .context("umbrella GPU unavailable")?;
        ensure!(
            Arc::ptr_eq(&bank.owner, &self.lighting_owner)
                && rows.len() <= bank.capacity
                && rig_start as usize <= rows.len(),
            "umbrella actual owner/capacity"
        );
        self.device_loss.check_owner(&bank.owner)?;
        ensure!(
            rows.iter().all(
                |r| bytemuck::cast_slice::<Instance, f32>(std::slice::from_ref(&r.instance))
                    .iter()
                    .all(|n| n.is_finite())
            ),
            "umbrella finite actual current pose"
        );
        let mut u = bank.upload.lock().unwrap();
        let same = u.epoch == epoch
            && u.map.ptr_eq(&Arc::downgrade(map))
            && u.rig_start == rig_start
            && u.data.len() == rows.len()
            && rows
                .iter()
                .zip(u.data.iter().zip(&u.ids))
                .all(|(r, (a, id))| r.instance == *a && r.id.encoded() == *id);
        if !same {
            u.data.clear();
            u.ids.clear();
            for row in rows {
                u.data.push(row.instance);
                u.ids.push(row.id.encoded());
            }
            u.rig_start = rig_start;
            u.epoch = epoch;
            u.map = Arc::downgrade(map);
            u.token = u
                .token
                .checked_add(1)
                .context("umbrella frame token exhausted")?;
        }
        Ok(())
    }
    pub fn clear_umbrellas(&self) {
        if let Some(b) = &self.umbrellas {
            let mut u = b.upload.lock().unwrap();
            u.data.clear();
            u.ids.clear();
            u.rig_start = 0;
            u.map = Weak::new();
        }
    }
    pub fn flush_umbrellas(&self) -> (u64, u64) {
        let Some(bank) = &self.umbrellas else {
            return (0, 0);
        };
        let mut u = bank.upload.lock().unwrap();
        if u.token == u.flushed || u.map.strong_count() == 0 {
            return (0, 0);
        }
        u.slot ^= 1;
        let bytes = (u.data.len() * 80) as u64;
        if bytes > 0 {
            self.queue
                .write_buffer(&bank.instances[u.slot], 0, bytemuck::cast_slice(&u.data));
        }
        u.flushed = u.token;
        (bytes, u64::from(bytes > 0))
    }
    pub fn umbrella_status(&self) -> Option<Status> {
        self.umbrellas.as_ref().map(|b| {
            let u = b.upload.lock().unwrap();
            Status {
                ready: true,
                capacity: b.capacity,
                count: u.data.len(),
                held_casters: u.data.len() - u.rig_start as usize,
                epoch: u.epoch,
                token: u.token,
                flushed: u.flushed,
                current_owner: u.map.strong_count() > 0,
                gpu_retained: (b.capacity * 160 + source::GEOMETRY_BYTES) as u64,
                gpu_allowance: GPU_ALLOWANCE_BYTES,
                cpu_allowance: CPU_ALLOWANCE_BYTES,
            }
        })
    }
}
impl Ready {
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        shadow: bool,
    ) {
        let u = self.upload.lock().unwrap();
        if u.map.strong_count() == 0 || u.flushed != u.token || u.data.is_empty() {
            return;
        }
        let start = if shadow { u.rig_start } else { 0 };
        if start as usize == u.data.len() {
            return;
        }
        pass.set_pipeline(if shadow { &self.shadow } else { &self.pipeline });
        pass.set_bind_group(1, &self.binds[u.slot], &[]);
        pass.set_vertex_buffer(0, self.geometry.slice(..));
        pass.draw(0..48, start..u.data.len() as u32);
        if shadow {
            stats.actor_draws += 1;
        }
        stats.umbrella_draws += 1;
        stats.umbrella_instances += (u.data.len() - start as usize) as u64;
        stats.triangles += (u.data.len() - start as usize) as u64 * 16;
    }
}
