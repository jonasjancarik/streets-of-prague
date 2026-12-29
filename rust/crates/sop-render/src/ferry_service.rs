//! Actual Source ferry bodies, pontoons and wakes. Core owns their sole motion.
crate::antialiasing::visit::fields!(Ready; opaque, glass; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    ferry_service::{GPU_LIMIT, Prepared, Vertex},
};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body { close: bool },
    Pier { stop: usize },
    Wake,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub ferry: usize,
    pub part: Part,
    pub model: [[f64; 4]; 4],
    pub opacity: f32,
}
impl Instance {
    fn page(&self, s: &Prepared) -> Result<usize> {
        let line = s
            .metadata
            .lines
            .get(self.ferry)
            .context("actual ferry identity")?;
        Ok(match self.part {
            Part::Body { close } => {
                if close {
                    line.street
                } else {
                    line.far
                }
            }
            Part::Pier { stop } => *line.piers.get(stop).context("actual ferry landing")?,
            Part::Wake => line.wake,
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
struct Draw {
    indices: Range<u32>,
    base: i32,
    row: u32,
    glass: bool,
    wake: bool,
    /// On Source RIVER_MODEL_LAYER (the body, far or street model, and the piers).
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
            .context("ferry_service source scene")?;
        r.check_source_owner(scene)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "ferry_service renderer/scene owner"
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
                    stats.ferry_draws += 1;
                    stats.ferry_glass_draws += u64::from(glass && !d.wake);
                    stats.ferry_wake_draws += u64::from(d.wake);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.ferry_parts += self.status.parts as u64;
    }
    /// Source RIVER_MODEL_LAYER (ferries.ts: the ferry body and its pontoon
    /// piers, never the wake), opaque or glass groups, with the bound river camera.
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
            stats.ferry_draws += 1;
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
                if d.glass == glass&&!d.wake {
                    p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
                    stats.ferry_draws += 1;
                    stats.ferry_glass_draws += u64::from(glass && !d.wake);
                    stats.ferry_wake_draws += u64::from(d.wake);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.ferry_parts += self.status.parts as u64;
    }
}
pub fn shader(prepared: &Prepared) -> Result<String> {
    shader_material(&prepared.metadata.source_material, include_str!("ferry_service.wgsl"))
}
pub(crate) fn shader_material(material: &sop_world::models::ferry_service::Material, fragment: &str) -> Result<String> {
    let s = source_shaders::atmosphere_shader(Family::World)?;
    let at = s
        .find("@vertex fn vs_main")
        .context("ferry_service shader seam")?;
    let tram = include_str!("tram_service.wgsl");
    let start = tram.find("// wear.ts").unwrap();
    let end = tram.find("@fragment fn fs_tram").unwrap();
    Ok(format!(
        "{}\n{}\n{}",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        &tram[start..end],
        fragment
            .replace(
                "FERRY_WEAR_FOOT",
                &format!("{:.9}", material.wear.foot)
            )
            .replace(
                "FERRY_WEAR_GRIME",
                &format!("{:.9}", material.wear.grime)
            )
            .replace(
                "FERRY_WEAR_STREAKS",
                &format!("{:.9}", material.wear.streaks)
            )
            .replace(
                "FERRY_WEAR_DUST",
                &format!("{:.9}", material.wear.dust)
            )
            .replace(
                "FERRY_WEAR_MOTTLE",
                &format!("{:.9}", material.wear.mottle)
            )
            .replace(
                "FERRY_GLASS_COLOUR",
                &format!(
                    "vec3({:.9},{:.9},{:.9})",
                    material.glass.colour_linear[0],
                    material.glass.colour_linear[1],
                    material.glass.colour_linear[2]
                )
            )
            .replace(
                "FERRY_GLASS_SPECULAR",
                &format!(
                    "vec3({:.9},{:.9},{:.9})",
                    material.glass.specular_linear[0],
                    material.glass.specular_linear[1],
                    material.glass.specular_linear[2]
                )
            )
            .replace(
                "FERRY_GLASS_ALPHA",
                &format!("{:.9}", material.glass.opacity)
            )
            .replace(
                "FERRY_GLASS_SHININESS",
                &format!("{:.9}", material.glass.shininess)
            )
    ))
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
            label: Some("Source ferry, pontoon and wake materials"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_ferry"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_ferry"),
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
impl Renderer {
    pub async fn prepare_ferry_service(&self, s: &Prepared) -> Result<Ready> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("ferry_service source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "ferry_service coherent source atmosphere"
        );
        let capacity = s.metadata.lines.len() * 2
            + s.data
                .ferries()
                .iter()
                .map(|f| f.stops.len())
                .sum::<usize>();
        let rows = |page: usize| s.metadata.models[page].groups.len().max(1);
        let row_capacity = s
            .metadata
            .lines
            .iter()
            .map(|l| {
                rows(l.far).max(rows(l.street))
                    + rows(l.wake)
                    + l.piers.iter().map(|&p| rows(p)).sum::<usize>()
            })
            .sum::<usize>();
        let bytes = (s.vertices.len() * size_of::<Vertex>()
            + s.indices.len() * 4
            + row_capacity * size_of::<Packed>()) as u64;
        ensure!(
            bytes + s.geometry_bytes() <= GPU_LIMIT,
            "ferry resident plus actual geometry upload overlap"
        );
        let code = shader(s)?;
        let atmosphere = &self
            .shared_atmosphere
            .as_ref()
            .context("ferry_service atmosphere")?
            .layout;
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source ferry_service LOD geometry"),
                contents: bytemuck::cast_slice(&s.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source ferry_service indices"),
                contents: bytemuck::cast_slice(&s.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fixed ferry_service poses"),
            size: (row_capacity * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fixed ferry_service pose layout"),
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
            label: Some("fixed ferry_service pose binding"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ferry_service unused binding group"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ferry_service unused binding"),
            layout: &empty_layout,
            entries: &[],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ferry_service coherent source layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&frame_layout),
                    Some(&empty_layout),
                    Some(atmosphere),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("authentic ferry_service materials"),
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
            anyhow::bail!("ferry_service GPU preparation: {e}")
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
    pub fn install_ferry_service(&mut self, ready: Ready, s: &Prepared) -> Result<()> {
        ready.check(self)?;
        ensure!(s.owns(&ready.asset), "ferry_service source identity");
        self.ferry_service = Some(ready);
        Ok(())
    }
    pub fn ferry_service_ready(&self, s: &Prepared) -> bool {
        self.ferry_service
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && s.owns(&r.asset))
    }
    pub(crate) fn check_ferry_service_source(&self) -> Result<()> {
        if let Some(f) = &self.ferry_service {
            f.check(self)?;
        }
        Ok(())
    }
    pub fn clear_ferry_service(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Ferry, []);
        if let Some(f) = &mut self.ferry_service {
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
    pub fn ferry_service_status(&self) -> Option<Status> {
        self.ferry_service.as_ref().map(|r| r.status)
    }
    pub fn retained_ferry_buffer_bytes(&self) -> u64 {
        self.ferry_service
            .as_ref()
            .map_or(0, |f| f.vertices.size() + f.indices.size() + f.poses.size())
    }
    pub fn retained_ferry_cpu_bytes(&self) -> usize {
        self.ferry_service.as_ref().map_or(0, |f| {
            size_of::<Ready>()
                + f.input.capacity() * size_of::<Instance>()
                + f.rows.capacity() * size_of::<Packed>()
                + f.draws.capacity() * size_of::<Draw>()
        })
    }
    pub fn update_ferry_service(&mut self, s: &Prepared, input: &[Instance]) -> Result<()> {
        ensure!(self.ferry_service_ready(s), "ferry actual prepared owner");
        let capacity = self.ferry_service.as_ref().unwrap().capacity;
        ensure!(
            input.len() <= capacity,
            "complete Source ferry instance capacity"
        );
        for (n, i) in input.iter().enumerate() {
            let _ = i.page(s)?;
            ensure!(
                !input[..n].iter().any(|old| old.ferry == i.ferry
                    && (old.part == i.part
                        || matches!((old.part, i.part), (Part::Body { .. }, Part::Body { .. })))),
                "duplicate actual ferry part"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            ensure!(
                m.is_finite()
                    && m.determinant() > 0.01
                    && m.inverse().is_finite()
                    && i.opacity.is_finite()
                    && (0. ..=1.).contains(&i.opacity),
                "finite ferry model/material"
            );
        }
        let f = self.ferry_service.as_mut().unwrap();
        if f.input == input {
            return Ok(());
        }
        f.rows.clear();
        f.draws.clear();
        let mut actors = [false; 64];
        let mut close = 0;
        for i in input {
            let page_index = i.page(s)?;
            let page = &s.metadata.models[page_index];
            let range = &s.ranges[page_index];
            actors[i.ferry] = true;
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
                    river: matches!(i.part, Part::Body { .. } | Part::Pier { .. }),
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
        ensure!(f.rows.len() <= f.row_capacity, "ferry fixed material rows");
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
            .context("ferry publication sequence")?;
        f.status.parts = input.len();
        f.status.actors = actors.into_iter().filter(|v| *v).count();
        f.status.close = close;
        f.status.wakes = input
            .iter()
            .filter(|i| matches!(i.part, Part::Wake))
            .count();
        f.status.draws = f.draws.len();
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Ferry, input.iter().filter_map(|i| {
            if !matches!(i.part, Part::Body { .. }) { return None; }
            let bounds = s.metadata.models[i.page(s).ok()?].bounds;
            Some(crate::dlss_nr::Actor::from_world(i.ferry as u64, 0, i.model, bounds))
        }));
        Ok(())
    }
}
