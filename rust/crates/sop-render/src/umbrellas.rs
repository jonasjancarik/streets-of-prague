//! Source crowd canopies and actual rig-held canopies share one retained mesh.
#[cfg(target_arch="wasm32")]
crate::antialiasing::visit::fields!(Ready; pipeline);
#[cfg(not(target_arch="wasm32"))]
crate::antialiasing::visit::fields!(Ready; pipeline, terraces, festive);
#[cfg(not(target_arch="wasm32"))]
#[path="festive.rs"]
pub mod festive;
#[cfg(not(target_arch="wasm32"))]
#[path="terraces.rs"]
pub mod terraces;
#[cfg(not(target_arch="wasm32"))]
#[path="birds.rs"]
pub mod birds;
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
pub const fn gpu_bytes(capacity:usize)->u64{(capacity*80*3+source::GEOMETRY_BYTES)as u64}
pub const GPU_ALLOWANCE_BYTES:u64=gpu_bytes(MAX_CAPACITY);
pub const PREPARATION_CPU_BYTES:usize=source::GEOMETRY_BYTES+64*1024;
/// Portable creation also runs the existing shared depth/filter String adapter.
/// Native already prepays this separate common shader allowance.
pub const PORTABLE_PREPARATION_CPU_BYTES:usize=PREPARATION_CPU_BYTES+crate::shadow_quality::SHADER_CPU_BYTES;
pub const fn retained_cpu_bytes(capacity:usize)->usize{cpu_bytes(capacity)-PREPARATION_CPU_BYTES}
pub const fn cpu_bytes(capacity:usize)->usize{size_of::<Option<Ready>>()
    + capacity * 88
    + source::GEOMETRY_BYTES
    + 64 * 1024
    + size_of::<MapIndex>()
    + 16}
pub const CPU_ALLOWANCE_BYTES:usize=cpu_bytes(MAX_CAPACITY);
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
    #[cfg(not(target_arch="wasm32"))]
    birds: Option<Box<birds::Bank>>,
    #[cfg(not(target_arch="wasm32"))]
    terraces: Option<terraces::Bank>,
    #[cfg(not(target_arch="wasm32"))]
    festive: Option<festive::Bank>,
    owner: Arc<()>,
    capacity: usize,
    vertex_instances:bool,
    geometry: wgpu::Buffer,
    instances: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    pipeline: crate::antialiasing::Pipeline,
    shadow: wgpu::RenderPipeline,
    upload: Mutex<Upload>,
}
pub(crate) fn shader(vertex_instances:bool) -> Result<String> {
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
    drop(s);
    if vertex_instances{
        let storage="@group(1) @binding(0)var<storage,read> instances:array<Instance>;";
        let entry="@builtin(instance_index)i:u32)->Out{let a=instances[i];";
        let replacement="@location(3)m0:vec4<f32>,@location(4)m1:vec4<f32>,@location(5)m2:vec4<f32>,@location(6)m3:vec4<f32>,@location(7)colour:vec4<f32>)->Out{let a=Instance(mat4x4(m0,m1,m2,m3),colour);";
        ensure!(result.matches(storage).count()==1&&result.matches(entry).count()==1,"umbrella vertex transport source contract");
        let at=result.find(storage).unwrap();result.replace_range(at..at+storage.len(),"");
        let target=result.len()-entry.len()+replacement.len();
        ensure!(result.capacity()+target<=64*1024,"umbrella shader transport old/new cold bytes");
        if target>result.capacity(){result.try_reserve_exact(target-result.len())?;}
        let at=result.find(entry).unwrap();result.replace_range(at..at+entry.len(),replacement);
    }
    Ok(result)
}
const CODE: &str = r#"
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0)var<uniform> camera:Camera;
struct Instance{matrix:mat4x4<f32>,colour:vec4<f32>};
@group(1) @binding(0)var<storage,read> instances:array<Instance>;
struct Out{@builtin(position)clip:vec4<f32>,@location(0)world:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec4<f32>,@location(3)depth:f32};
@vertex fn vs_umbrella(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@builtin(instance_index)i:u32)->Out{let a=instances[i];let w=a.matrix*vec4(p,1.);var o:Out;o.clip=camera.view_projection*w;o.depth=o.clip.w;o.world=w.xyz;o.normal=mat3x3(a.matrix[0].xyz,a.matrix[1].xyz,a.matrix[2].xyz)*n;o.colour=vec4(c*a.colour.rgb,a.colour.w);return o;}
@fragment fn fs_umbrella(i:Out,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{if !front && i.colour.w<0.{discard;}let n=normalize(i.normal)*select(-1.,1.,front);return source_apply_fog(vec4(source_lambert(i.colour.rgb,n,i.world),1.),i.depth);}
"#;
#[derive(serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub vertex_instances:bool,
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
#[derive(Clone,Copy,PartialEq)]
enum Surface {
    Cloth,
    #[cfg(not(target_arch="wasm32"))] Wood,
    #[cfg(not(target_arch="wasm32"))] Tent,
    #[cfg(not(target_arch="wasm32"))] Festive,
    #[cfg(not(target_arch="wasm32"))] Glow,
}
impl Renderer {
    fn canopy_pipelines(&self,pl:&wgpu::PipelineLayout,module:&wgpu::ShaderModule,samples:u32,vertex_instances:bool,surface:Surface)
        -> (crate::antialiasing::Pipeline, wgpu::RenderPipeline, Vec<impl Future<Output = Result<()>> + use<>>)
    {
        let timber = surface!=Surface::Cloth;
        #[cfg(not(target_arch="wasm32"))]
        let (cull,mask,glow)=(matches!(surface,Surface::Wood|Surface::Festive),surface==Surface::Festive,surface==Surface::Glow);
        #[cfg(target_arch="wasm32")]
        let (cull,mask,glow)=(false,false,false);
        const WOOD:[wgpu::VertexAttribute;4]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,8=>Float32x2];
        const ATTR: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        const INSTANCE_ATTR:[wgpu::VertexAttribute;5]=wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4];
        let vertex=Some(wgpu::VertexBufferLayout{array_stride:if timber{44}else{36},step_mode:wgpu::VertexStepMode::Vertex,attributes:if timber{&WOOD}else{&ATTR}});
        let pose=Some(wgpu::VertexBufferLayout{array_stride:80,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTR});
        let storage_layouts=[vertex.clone()];let vertex_layouts=[vertex,pose];
        let targets = [Some(wgpu::ColorTargetState {
                                format: crate::source_scene::SCENE_FORMAT,
                                blend: glow.then_some(wgpu::BlendState{color:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::One,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add},alpha:wgpu::BlendComponent::OVER}),
                                write_mask: wgpu::ColorWrites::ALL,
                            })];
        let pipeline = |shadow| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some(if timber {"Source folding chairs and parasol frame"} else if shadow {
                        "Source rig-held umbrella caster"
                    } else {
                        "Source crowd/rig umbrella"
                    }),
                    layout: Some(pl),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some("vs_umbrella"),
                        compilation_options: Default::default(),
                        buffers: if vertex_instances{&vertex_layouts}else{&storage_layouts},
                    },
                    fragment: if shadow && mask {
                        Some(wgpu::FragmentState{module,entry_point:Some("fs_festive_shadow"),compilation_options:Default::default(),targets:&[]})
                    } else if shadow {
                        None
                    } else {
                        Some(wgpu::FragmentState {
                            module,
                            entry_point: Some("fs_umbrella"),
                            compilation_options: Default::default(),
                            targets: &targets,
                        })
                    },
                    primitive: wgpu::PrimitiveState {
                        cull_mode: cull.then_some(if shadow{wgpu::Face::Front}else{wgpu::Face::Back}),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!glow),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: if glow{wgpu::DepthBiasState{constant:-2,slope_scale:-2.,clamp:0.}}else{Default::default()},
                    }),
                    multisample: wgpu::MultisampleState {
                        count: if shadow { 1 } else { samples },
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        };
        use crate::antialiasing::street_variants;
        let ([colour, shadow], workers) = street_variants::prepare(
            self, |slot| pipeline(slot == 1), street_variants::pop,
        );
        (colour, crate::antialiasing::raw(shadow), workers)
    }
    pub async fn prepare_umbrellas(&mut self, capacity: usize, samples: u32) -> Result<()> {
        ensure!(
            self.umbrellas.is_none() && capacity > 0 && capacity <= MAX_CAPACITY,
            "Source umbrella funded capacity"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("umbrella actual atmosphere")?;
        let limits=self.device.limits();
        let vertex_instances=limits.max_storage_buffers_per_shader_stage==0;
        ensure!(limits.max_buffer_size>=(capacity*80)as u64,"umbrella instance buffer device limit");
        ensure!(if vertex_instances{limits.max_vertex_attributes>=8&&limits.max_vertex_buffers>=2&&limits.max_vertex_buffer_array_stride>=80}else{limits.max_storage_buffer_binding_size>=(capacity*80)as u64},"umbrella actual storage/vertex transport limits");
        let geometry = source::geometry()?;
        let code = shader(vertex_instances)?;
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
                usage: (if vertex_instances{wgpu::BufferUsages::VERTEX}else{wgpu::BufferUsages::STORAGE}) | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let storage_layout = [wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(80),
            },
            count: None,
        }];
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source umbrella matrix/linear palette"),
                entries: if vertex_instances{&[]}else{&storage_layout},
            });
        let binds = std::array::from_fn(|i| {
            let storage_entries = [wgpu::BindGroupEntry {
                binding: 0,
                resource: instances[i].as_entire_binding(),
            }];
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source umbrella current/candidate"),
                layout: &layout,
                entries: if vertex_instances{&[]}else{&storage_entries},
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
        let (pipeline,shadow,workers)=self.canopy_pipelines(&pl,&module,samples,vertex_instances,Surface::Cloth);
        let ready = Ready {
            #[cfg(not(target_arch="wasm32"))]
            birds: None,
            owner: self.lighting_owner.clone(),
            capacity,vertex_instances,
            geometry: vertices,
            instances,
            binds,
            pipeline,shadow,
            #[cfg(not(target_arch="wasm32"))]
            terraces: None,
            #[cfg(not(target_arch="wasm32"))]
            festive: None,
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
        #[cfg(target_arch="wasm32")]
        let submission=self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        #[cfg(target_arch="wasm32")]
        if let Err(error)=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,std::time::Duration::from_secs(30),"Source umbrella preparation acknowledgement").await{self.device.destroy();drop(validation);drop(oom);return Err(error);}
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers { errors.await?; }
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
                ready: true,vertex_instances:b.vertex_instances,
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
        #[cfg(not(target_arch="wasm32"))]
        self.draw_birds(pass,stats,shadow);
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
        if self.vertex_instances{pass.set_vertex_buffer(1,self.instances[u.slot].slice(u64::from(start)*80..u.data.len()as u64*80));pass.draw(0..48,0..u.data.len()as u32-start);}else{pass.draw(0..48, start..u.data.len() as u32);}
        if shadow {
            stats.actor_draws += 1;
        }
        stats.umbrella_draws += 1;
        stats.umbrella_instances += (u.data.len() - start as usize) as u64;
        stats.triangles += (u.data.len() - start as usize) as u64 * 16;
    }
}
