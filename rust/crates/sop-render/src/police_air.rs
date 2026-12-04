//! Actual helicopter GLB/cockpit/material pages. Core retains flight authority.
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    police_air::{PreparedPoliceAir, Vertex},
};
use std::{mem::size_of, ops::Range, sync::Arc};
#[path = "police_air_fx.rs"]
mod fx;
pub use fx::{Spot, shader as effect_shader};

#[derive(Clone, Copy)]
pub struct Instance {
    /// Full semantic Source epoch/serial, in the aircraft namespace.
    pub key: u64,
    pub state: sop_core::police::air::Snapshot,
    pub street: bool,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    wear: [f32; 4],
    material: [f32; 4],
    specular: [f32; 4],
}
struct Draw {
    vertices: Range<u32>,
    row: u32,
    pipeline: usize,
}
pub struct Ready {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    poses: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipelines: [crate::sun_shadows::Pipeline; 8],
    effects: fx::Effects,
    capacity: usize,
    rows: Vec<Packed>,
    draws: Vec<Draw>,
    ids: Vec<u64>,
    sequence: u64,
    bytes: u64,
}
#[derive(serde::Serialize)]
pub struct Status<'a> {
    pub keys: &'a [u64],
    pub capacity: usize,
    pub draws: usize,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
    pub sequence: u64,
}
pub fn shader() -> Result<String> {
    let source = source_shaders::atmosphere_shader(Family::World)?;
    let at = source
        .find("@vertex fn vs_main")
        .context("police air Source shader")?;
    let tram = include_str!("tram_service.wgsl");
    let noise = &tram[tram.find("// wear.ts").unwrap()..tram.find("@fragment fn fs_tram").unwrap()];
    Ok(format!(
        "{}\n{}\n{}",
        source[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        noise,
        include_str!("police_air.wgsl")
    ))
}
fn groups(source: &PreparedPoliceAir) -> usize {
    source
        .page(false)
        .groups
        .len()
        .max(source.page(true).groups.len())
}
pub fn gpu_bytes(source: &PreparedPoliceAir, capacity: usize) -> Result<u64> {
    ensure!(capacity > 0, "actual nonempty air draw allocation");
    let bytes = capacity
        .checked_mul(groups(source))
        .and_then(|n| n.checked_mul(size_of::<Packed>()))
        .and_then(|n| n.checked_add(std::mem::size_of_val(source.vertices())))
        .context("police air GPU invoice arithmetic")?;
    Ok((bytes + fx::gpu_bytes()) as u64)
}
pub fn coordinator_bytes(source: &PreparedPoliceAir, capacity: usize) -> Result<usize> {
    capacity
        .checked_mul(groups(source))
        .and_then(|n| n.checked_mul(size_of::<Packed>() + size_of::<Draw>()))
        .and_then(|n| {
            n.checked_add(capacity * size_of::<u64>() + size_of::<Ready>() + fx::cpu_bytes())
        })
        .context("police air CPU coordinator arithmetic")
}
impl Ready {
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r.source_scene.as_ref().context("police air Source scene")?;
        r.check_source_owner(scene)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "police air GPU owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, shared, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for transparent in [false, true] {
            for draw in &self.draws {
                if (draw.pipeline & 1 != 0) == transparent {
                    pass.set_pipeline(&self.pipelines[draw.pipeline]);
                    pass.draw(draw.vertices.clone(), draw.row..draw.row + 1);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(draw.vertices.end - draw.vertices.start) / 3;
                }
            }
        }
        self.effects.draw(pass, stats);
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for transparent in [false, true] {
            for draw in &self.draws {
                if (draw.pipeline & 1 != 0) == transparent {
                    pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&self.pipelines[draw.pipeline]));
                    pass.draw(draw.vertices.clone(), draw.row..draw.row + 1);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(draw.vertices.end - draw.vertices.start) / 3;
                }
            }
        }

    }
    pub fn status(&self) -> Status<'_> {
        Status {
            keys: &self.ids,
            capacity: self.capacity,
            draws: self.draws.len(),
            gpu_bytes: self.bytes,
            cpu_bytes: size_of::<Self>()
                + self.rows.capacity() * size_of::<Packed>()
                + self.draws.capacity() * size_of::<Draw>()
                + self.ids.capacity() * size_of::<u64>()
                + fx::cpu_bytes(),
            sequence: self.sequence,
        }
    }
}
impl Renderer {
    /// Host holds actual CPU coordinator and upload overlap under its cache
    /// before allocation. GPU resources retain the existing device/presentation
    /// admission; their independent byte invoice is not a cache GPU debit.
    pub async fn prepare_police_air(
        &self,
        source: &PreparedPoliceAir,
        capacity: usize,
    ) -> Result<Ready> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("police air actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "police air atmosphere profile"
        );
        let bytes = gpu_bytes(source, capacity)?;
        let row_count = capacity * groups(source);
        ensure!(
            (row_count * size_of::<Packed>()) as u64
                <= self.device.limits().max_storage_buffer_binding_size,
            "police air storage limit"
        );
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertices = crate::buffer_upload::create(
            &self.device,
            "actual helicopter GLB and Source cockpit",
            bytemuck::cast_slice(source.vertices()),
            wgpu::BufferUsages::VERTEX,
        )?;
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source helicopter material poses"),
            size: (row_count * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source police air material poses"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            (row_count * size_of::<Packed>()) as u64,
                        ),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source police air poses"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("police air empty"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("police air empty"),
            layout: &empty_layout,
            entries: &[],
        });
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("police air shared atmosphere")?
            .layout;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("authentic police air Source materials"),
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
                label: Some("actual police air Source shader"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            });
        const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32,4=>Float32,5=>Float32];
        let pipelines = std::array::from_fn(|flags| {
            crate::sun_shadows::Pipeline::new(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source helicopter material flags"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_air"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTR,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_air"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: SCENE_FORMAT,
                            blend: if flags & 1 != 0 {
                                Some(wgpu::BlendState::ALPHA_BLENDING)
                            } else {
                                None
                            },
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if flags & 4 != 0 {
                            None
                        } else {
                            Some(wgpu::Face::Back)
                        },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(flags & 2 != 0),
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
        let effects = fx::Effects::prepare(self, shared, scene.sample_count())?;
        // pop() removes the scope immediately, before its future is awaited.
        // OOM was pushed last; early Err/cancellation also drops these guards
        // in this reverse declaration order, with no await while they are live.
        let oom = oom.pop();
        let validation = validation.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        if let Some(error) = validation.await.or(oom.await) {
            anyhow::bail!("police air GPU preparation: {error}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(Ready {
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            poses,
            bind,
            empty,
            pipelines,
            effects,
            capacity,
            rows: Vec::with_capacity(row_count),
            draws: Vec::with_capacity(row_count),
            ids: Vec::with_capacity(capacity),
            sequence: 0,
            bytes,
        })
    }
    pub fn install_police_air(&mut self, ready: Ready, source: &PreparedPoliceAir) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "police air install actual asset");
        self.police_air = Some(ready);
        Ok(())
    }
    pub fn police_air_ready(&self, source: &PreparedPoliceAir, capacity: usize) -> bool {
        self.police_air.as_ref().is_some_and(|p| {
            p.check(self).is_ok() && source.owns(&p.asset) && p.capacity >= capacity
        })
    }
    pub fn clear_police_air(&mut self) {
        if let Some(ready) = &mut self.police_air {
            ready.rows.clear();
            ready.draws.clear();
            ready.ids.clear();
            ready.effects.clear();
        }
    }
    pub fn update_police_effects(
        &mut self,
        source: &PreparedPoliceAir,
        traces: &sop_core::police::Tracers,
        spot: Option<Spot>,
    ) -> Result<()> {
        ensure!(
            self.police_air_ready(source, 1),
            "police effects actual GPU owner"
        );
        self.police_air
            .as_mut()
            .unwrap()
            .effects
            .update(&self.queue, traces, spot)
    }
    pub fn police_air_status(&self) -> Option<Status<'_>> {
        self.police_air.as_ref().map(Ready::status)
    }
    pub fn update_police_air(
        &mut self,
        source: &PreparedPoliceAir,
        input: &[Instance],
    ) -> Result<()> {
        ensure!(
            self.police_air_ready(source, input.len()),
            "police air complete current owner/capacity"
        );
        let ready = self.police_air.as_mut().unwrap();
        for (n, instance) in input.iter().enumerate() {
            let h = instance.state;
            ensure!(
                instance.key >> 32 != 0
                    && instance.key as u32 != 0
                    && !input[..n].iter().any(|old| old.key == instance.key)
                    && !h.gone,
                "police air full identity"
            );
            ensure!(
                h.point
                    .into_iter()
                    .chain(h.velocity)
                    .chain([h.z, h.heading, h.pitch, h.roll, h.blades, h.fan])
                    .all(f64::is_finite),
                "police air finite current pose"
            );
        }
        ready.rows.clear();
        ready.draws.clear();
        ready.ids.clear();
        for instance in input {
            let h = instance.state;
            let page = source.page(instance.street);
            let body =
                glam::DMat4::from_translation(glam::DVec3::new(h.point[0], h.z, -h.point[1]))
                    * glam::DMat4::from_quat(glam::DQuat::from_euler(
                        glam::EulerRot::YZX,
                        h.heading,
                        h.pitch,
                        h.roll,
                    ));
            for group in &page.groups {
                let (hub, rotation) = match group.part {
                    1 => (page.rotor_hub, glam::DMat4::from_rotation_y(h.blades)),
                    2 => (page.tail_hub, glam::DMat4::from_rotation_z(h.fan)),
                    _ => ([0.; 3], glam::DMat4::IDENTITY),
                };
                let hub = glam::DVec3::from_array(hub);
                let model = body
                    * glam::DMat4::from_translation(hub)
                    * rotation
                    * glam::DMat4::from_translation(-hub);
                let (wear, has, mottle) = group.wear.as_ref().map_or(([0.; 4], 0., 0.), |w| {
                    ([w.foot, w.grime, w.streaks, w.dust], 1., w.mottle)
                });
                let row = ready.rows.len() as u32;
                ready.rows.push(Packed {
                    model: model.as_mat4().to_cols_array_2d(),
                    normal: model.inverse().transpose().as_mat4().to_cols_array_2d(),
                    wear,
                    material: [f32::from(group.basic), has, mottle, 0.],
                    specular: [
                        group.specular[0],
                        group.specular[1],
                        group.specular[2],
                        if group.phong { group.shininess } else { 0. },
                    ],
                });
                let first = page.offset / size_of::<Vertex>() + group.start;
                ready.draws.push(Draw {
                    vertices: first as u32..(first + group.vertices) as u32,
                    row,
                    pipeline: usize::from(group.transparent)
                        | (usize::from(group.depth_write) << 1)
                        | (usize::from(group.double_side) << 2),
                });
            }
            ready.ids.push(instance.key);
        }
        if !ready.rows.is_empty() {
            self.queue
                .write_buffer(&ready.poses, 0, bytemuck::cast_slice(&ready.rows));
        }
        ready.sequence = ready
            .sequence
            .checked_add(1)
            .context("police air draw sequence")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn authentic_air_material_and_source_gun_search_shaders_validate() {
        for code in [super::shader().unwrap(), super::effect_shader().unwrap()] {
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        }
    }
}
