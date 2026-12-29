//! Actual Source boat bodies, pontoons and wakes. Core owns their sole motion.
crate::antialiasing::visit::fields!(Ready; opaque, glass; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    boats::{GPU_LIMIT, Prepared},
    ferry_service::Vertex,
};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body { close: bool },
    Occupants,
    Wake,
}
impl Part {
    // boats.ts marks only the hull mesh for both reflections and shadows.
    // cruiseCabin.ts adds a separate receive-only occupant mesh.
    fn hull(self) -> bool {
        matches!(self, Self::Body { .. })
    }
}
#[cfg(test)]
#[test]
fn both_hulls_cast_but_the_saloon_and_wake_do_not() {
    use Part::*;
    assert_eq!([Body { close: false }, Body { close: true }, Occupants, Wake].map(Part::hull),
        [true, true, false, false]);
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub boat: usize,
    pub part: Part,
    pub model: [[f64; 4]; 4],
    pub opacity: f32,
}
impl Instance {
    fn page(&self, s: &Prepared) -> Result<usize> {
        let boat = s
            .metadata
            .boats
            .get(self.boat)
            .context("actual boat identity")?;
        Ok(match self.part {
            Part::Body { close } => {
                if close {
                    boat.street
                } else {
                    boat.far
                }
            }
            Part::Occupants => {
                ensure!(
                    boat.kind == sop_core::boats::Kind::Cruise,
                    "only actual cruiser crew"
                );
                s.metadata.occupants
            }
            Part::Wake => boat.wake.context("only actual cruise wake")?,
        })
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    control: [f32; 4],
}
const _: [(); 144] = [(); size_of::<Packed>()];
struct Draw {
    indices: Range<u32>,
    base: i32,
    row: u32,
    glass: bool,
    wake: bool,
    /// On Source RIVER_MODEL_LAYER (the hull: far or street model).
    river: bool,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub parts: usize,
    pub actors: usize,
    pub draws: usize,
    pub close: usize,
    pub wakes: usize,
    pub bytes: u64,
    pub sequence: u64,
}
pub struct Ready {
    capacity: usize,
    row_capacity: usize,
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    opaque: crate::sun_shadows::Pipeline,
    glass: crate::sun_shadows::Pipeline,
    input: Vec<Instance>,
    rows: Vec<Packed>,
    draws: Vec<Draw>,
    status: Status,
}
impl Ready {
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r
            .source_scene
            .as_ref()
            .context("river_boats source scene")?;
        r.check_source_owner(scene)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "river_boats renderer/scene owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.draws.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_bind_group(3, shared, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for glass in [false, true] {
            p.set_pipeline(if glass { &self.glass } else { &self.opaque });
            for d in &self.draws {
                if d.glass == glass {
                    p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
                    stats.boat_draws += 1;
                    stats.boat_glass_draws += u64::from(glass && !d.wake);
                    stats.boat_wake_draws += u64::from(d.wake);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.boat_parts += self.status.parts as u64;
    }
    /// Source RIVER_MODEL_LAYER (boats.ts: the hull mesh, never its occupants
    /// child or the wake), opaque or glass groups, with the bound river camera.
    pub(crate) fn draw_river<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        glass: bool,
        stats: &mut DrawStats,
    ) {
        if !self.draws.iter().any(|d| d.river && d.glass == glass) {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_bind_group(3, shared, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.set_pipeline(if glass { &self.glass } else { &self.opaque });
        for d in self.draws.iter().filter(|d| d.river && d.glass == glass) {
            p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
            stats.boat_draws += 1;
            stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.draws.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for glass in [false, true] {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if glass { &self.glass } else { &self.opaque }));
            for d in &self.draws {
                if d.glass == glass && d.river {
                    p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
                    stats.boat_draws += 1;
                    stats.boat_glass_draws += u64::from(glass && !d.wake);
                    stats.boat_wake_draws += u64::from(d.wake);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.boat_parts += self.status.parts as u64;
    }
}
pub fn shader(prepared: &Prepared) -> Result<String> {
    crate::ferry_service::shader_material(
        &prepared.metadata.source_material,
        include_str!("river_boats.wgsl"),
    )
}

fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    glass: bool,
) -> crate::sun_shadows::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32,4=>Float32x2];
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source boat, pontoon and wake materials"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_boat"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_boat"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: if glass { None } else { Some(wgpu::Face::Back) },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!glass),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
}
fn capacities(s: &Prepared) -> (usize, usize) {
    let capacity = s.metadata.boats.len() * 3;
    let rows = |page: usize| s.metadata.models[page].groups.len().max(1);
    let row_capacity = s
        .metadata
        .boats
        .iter()
        .map(|b| {
            rows(b.far).max(rows(b.street))
                + b.wake.map_or(0, rows)
                + if b.kind == sop_core::boats::Kind::Cruise {
                    rows(s.metadata.occupants)
                } else {
                    0
                }
        })
        .sum::<usize>();
    (capacity, row_capacity)
}
/// Exact production Vec payloads allocated by prepare/update, before allocation.
pub fn cpu_preparation_bytes(s: &Prepared) -> usize {
    let (capacity, rows) = capacities(s);
    size_of::<Ready>()
        + capacity * size_of::<Instance>()
        + rows * (size_of::<Packed>() + size_of::<Draw>())
}
impl Renderer {
    pub async fn prepare_river_boats(&self, s: &Prepared) -> Result<Ready> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("river_boats source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "river_boats coherent source atmosphere"
        );
        let (capacity, row_capacity) = capacities(s);
        let bytes = (s.vertices.len() * size_of::<Vertex>()
            + s.indices.len() * 4
            + row_capacity * size_of::<Packed>()) as u64;
        ensure!(
            bytes + s.geometry_bytes() <= GPU_LIMIT,
            "boat resident plus actual geometry upload overlap"
        );
        let code = shader(s)?;
        let atmosphere = &self
            .shared_atmosphere
            .as_ref()
            .context("river_boats atmosphere")?
            .layout;
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source river_boats LOD geometry"),
                contents: bytemuck::cast_slice(&s.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source river_boats indices"),
                contents: bytemuck::cast_slice(&s.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fixed river_boats poses"),
            size: (row_capacity * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fixed river_boats pose layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            (row_capacity * size_of::<Packed>()) as u64,
                        ),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fixed river_boats pose binding"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("river_boats unused binding group"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("river_boats unused binding"),
            layout: &empty_layout,
            entries: &[],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("river_boats coherent source layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&frame_layout),
                    Some(&empty_layout),
                    Some(atmosphere),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("authentic river_boats materials"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        use crate::antialiasing::street_variants;
        let ([opaque, glass], workers) = street_variants::prepare(
            self,
            |slot| pipeline(self, &module, &layout, scene.sample_count(), slot == 1),
            street_variants::pop,
        );
        // wgpu scopes are a LIFO stack; create both pop futures before waiting.
        let oom = oom.pop();
        let validation = validation.pop();
        let submitted = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submitted),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        for errors in workers {
            errors.await?;
        }
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("river_boats GPU preparation: {e}")
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(Ready {
            capacity,
            row_capacity,
            asset: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            bind,
            empty,
            opaque,
            glass,
            input: Vec::with_capacity(capacity),
            rows: Vec::with_capacity(row_capacity),
            draws: Vec::with_capacity(row_capacity),
            status: Status {
                bytes,
                ..Default::default()
            },
        })
    }
    pub fn install_river_boats(&mut self, ready: Ready, s: &Prepared) -> Result<()> {
        ready.check(self)?;
        ensure!(s.owns(&ready.asset), "river_boats source identity");
        self.river_boats = Some(ready);
        Ok(())
    }
    pub fn river_boats_ready(&self, s: &Prepared) -> bool {
        self.river_boats
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && s.owns(&r.asset))
    }
    pub(crate) fn check_river_boats_source(&self) -> Result<()> {
        if let Some(f) = &self.river_boats {
            f.check(self)?;
        }
        Ok(())
    }
    pub fn clear_river_boats(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Boat, []);
        if let Some(f) = &mut self.river_boats {
            f.input.clear();
            f.rows.clear();
            f.draws.clear();
            f.status.parts = 0;
            f.status.actors = 0;
            f.status.draws = 0;
            f.status.close = 0;
            f.status.wakes = 0;
        }
    }
    pub fn river_boats_status(&self) -> Option<Status> {
        self.river_boats.as_ref().map(|r| r.status)
    }
    pub fn retained_boat_buffer_bytes(&self) -> u64 {
        self.river_boats
            .as_ref()
            .map_or(0, |f| f.vertices.size() + f.indices.size() + f.poses.size())
    }
    pub fn retained_boat_cpu_bytes(&self) -> usize {
        self.river_boats.as_ref().map_or(0, |f| {
            size_of::<Ready>()
                + f.input.capacity() * size_of::<Instance>()
                + f.rows.capacity() * size_of::<Packed>()
                + f.draws.capacity() * size_of::<Draw>()
        })
    }
    pub fn update_river_boats(&mut self, s: &Prepared, input: &[Instance]) -> Result<()> {
        ensure!(self.river_boats_ready(s), "boat actual prepared owner");
        let capacity = self.river_boats.as_ref().unwrap().capacity;
        ensure!(
            input.len() <= capacity,
            "complete Source boat instance capacity"
        );
        for (n, i) in input.iter().enumerate() {
            let _ = i.page(s)?;
            ensure!(
                !input[..n].iter().any(|old| old.boat == i.boat
                    && (old.part == i.part
                        || matches!((old.part, i.part), (Part::Body { .. }, Part::Body { .. })))),
                "duplicate actual boat part"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            ensure!(
                m.is_finite()
                    && m.determinant() > 0.01
                    && m.inverse().is_finite()
                    && i.opacity.is_finite()
                    && (0. ..=1.).contains(&i.opacity),
                "finite boat model/material"
            );
        }
        let f = self.river_boats.as_mut().unwrap();
        if f.input == input {
            return Ok(());
        }
        f.rows.clear();
        f.draws.clear();
        let mut actors = [false; 13];
        let mut close = 0;
        for i in input {
            let page_index = i.page(s)?;
            let page = &s.metadata.models[page_index];
            let range = &s.ranges[page_index];
            actors[i.boat] = true;
            close += usize::from(matches!(i.part, Part::Body { close: true }));
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            let mut group = |start: u32, count: u32, glass: bool| {
                let row = f.rows.len() as u32;
                f.rows.push(Packed {
                    model: m.as_mat4().to_cols_array_2d(),
                    normal: m.inverse().transpose().as_mat4().to_cols_array_2d(),
                    control: [
                        if matches!(i.part, Part::Wake) {
                            2.
                        } else if matches!(i.part, Part::Occupants) {
                            3.
                        } else if glass {
                            1.
                        } else {
                            0.
                        },
                        i.opacity,
                        0.,
                        0.,
                    ],
                });
                f.draws.push(Draw {
                    indices: range.indices.start + start..range.indices.start + start + count,
                    base: range.vertices.start as i32,
                    row,
                    glass: glass || matches!(i.part, Part::Wake),
                    wake: matches!(i.part, Part::Wake),
                    river: i.part.hull(),
                });
            };
            if page.groups.is_empty() {
                group(0, page.indices as u32, false);
            } else {
                for g in &page.groups {
                    group(g.start, g.count, g.material == 1);
                }
            }
        }
        ensure!(f.rows.len() <= f.row_capacity, "boat fixed material rows");
        if !f.rows.is_empty() {
            self.queue
                .write_buffer(&f.poses, 0, bytemuck::cast_slice(&f.rows));
        }
        f.input.clear();
        f.input.extend_from_slice(input);
        f.status.sequence = f
            .status
            .sequence
            .checked_add(1)
            .context("boat publication sequence")?;
        f.status.parts = input.len();
        f.status.actors = actors.into_iter().filter(|v| *v).count();
        f.status.close = close;
        f.status.wakes = input
            .iter()
            .filter(|i| matches!(i.part, Part::Wake))
            .count();
        f.status.draws = f.draws.len();
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Boat, input.iter().filter_map(|i| {
            if !matches!(i.part, Part::Body { .. }) { return None; }
            let bounds = s.metadata.models[i.page(s).ok()?].bounds;
            Some(crate::dlss_nr::Actor::from_world(i.boat as u64, 0, i.model, bounds))
        }));
        Ok(())
    }
}
