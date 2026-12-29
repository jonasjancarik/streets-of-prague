//! Fixed genuine three-car geometry; rail/gameplay authority stays in native host.
crate::antialiasing::visit::fields!(Ready; opaque, glass; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ModelIdentity,
    funicular::{GPU_LIMIT, Prepared, Vertex},
};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
const PARTS: usize = 4;
const ROWS: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub car: usize,
    pub page: usize,
    pub model: [[f64; 4]; 4],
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
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub parts: usize,
    pub actors: usize,
    pub draws: usize,
    pub close: usize,
    pub bytes: u64,
    pub sequence: u64,
}
pub struct Ready {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    bind: wgpu::BindGroup,
    environment: Arc<()>,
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
        let scene = r.source_scene.as_ref().context("funicular source scene")?;
        r.check_source_owner(scene)?;
        ensure!(Arc::ptr_eq(&self.environment,&r.car_environment()?.token),"rail environment owner replaced");
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "funicular renderer/scene owner"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.draws.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_bind_group(3, shared, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for glass in [false, true] {
            p.set_pipeline(if glass { &self.glass } else { &self.opaque });
            for d in &self.draws {
                if d.glass == glass {
                    p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
                    stats.funicular_draws += 1;
                    stats.funicular_glass_draws += u64::from(glass);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.funicular_parts += self.status.parts as u64;
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.draws.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for glass in [false, true] {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if glass { &self.glass } else { &self.opaque }));
            for d in &self.draws {
                if d.glass == glass {
                    p.draw_indexed(d.indices.clone(), d.base, d.row..d.row + 1);
                    stats.funicular_draws += 1;
                    stats.funicular_glass_draws += u64::from(glass);
                    stats.actor_draws += 1;
                    stats.triangles += u64::from(d.indices.end - d.indices.start) / 3;
                }
            }
        }
        stats.funicular_parts += self.status.parts as u64;
    }
}
pub fn shader() -> Result<String> {
    let s = source_shaders::vehicle_atmosphere()?;
    let at = s
        .find("@vertex fn vs_main")
        .context("funicular shader seam")?;
    let tram = include_str!("tram_service.wgsl");
    let start = tram.find("// wear.ts").unwrap();
    let end = tram.find("@fragment fn fs_tram").unwrap();
    Ok(format!(
        "{}\n{}\n{}\n{}",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        &tram[start..end],
        crate::car_environment::frame::rail_wgsl(),
        include_str!("funicular.wgsl")
    ))
}
fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    glass: bool,
) -> crate::sun_shadows::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32];
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source funicular car materials"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_funi"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_funi"),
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
    pub async fn prepare_funicular(&self, s: &Prepared) -> Result<Ready> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("funicular source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "funicular coherent source atmosphere"
        );
        let bytes = (s.vertices.len() * size_of::<Vertex>()
            + s.indices.len() * 4
            + ROWS * size_of::<Packed>()) as u64;
        ensure!(bytes <= GPU_LIMIT, "fixed funicular GPU byte bound");
        let code=shader()?;
        let atmosphere=&self.shared_atmosphere.as_ref().context("funicular atmosphere")?.layout;
        let environment = self.car_environment()?;
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source funicular LOD geometry"),
                contents: bytemuck::cast_slice(&s.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source funicular indices"),
                contents: bytemuck::cast_slice(&s.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fixed funicular poses"),
            size: (ROWS * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fixed funicular pose layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            (ROWS * size_of::<Packed>()) as u64,
                        ),
                    },
                    count: None,
                }],
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fixed funicular pose binding"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: poses.as_entire_binding(),
            }],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("funicular coherent source layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&frame_layout),
                    Some(&environment.layout),
                    Some(atmosphere),
                ],
                immediate_size: 0,
            });
        let module = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("authentic funicular materials"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            });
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
            anyhow::bail!("funicular GPU preparation: {e}")
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        Ok(Ready {
            asset: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            indices,
            poses,
            bind,
            environment: environment.token.clone(),
            opaque,
            glass,
            input: Vec::with_capacity(PARTS),
            rows: Vec::with_capacity(ROWS),
            draws: Vec::with_capacity(ROWS),
            status: Status {
                bytes,
                ..Default::default()
            },
        })
    }
    pub fn install_funicular(&mut self, ready: Ready, s: &Prepared) -> Result<()> {
        ready.check(self)?;
        ensure!(s.owns(&ready.asset), "funicular source identity");
        self.funicular = Some(ready);
        Ok(())
    }
    pub fn funicular_ready(&self, s: &Prepared) -> bool {
        self.funicular
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && s.owns(&r.asset))
    }
    pub(crate) fn check_funicular_source(&self) -> Result<()> {
        if let Some(f) = &self.funicular {
            f.check(self)?;
        }
        Ok(())
    }
    pub fn clear_funicular(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Funicular, []);
        if let Some(f) = &mut self.funicular {
            f.input.clear();
            f.rows.clear();
            f.draws.clear();
            f.status.parts = 0;
            f.status.actors = 0;
            f.status.draws = 0;
            f.status.close = 0;
        }
    }
    pub fn funicular_status(&self) -> Option<Status> {
        self.funicular.as_ref().map(|r| r.status)
    }
    pub fn update_funicular(&mut self, s: &Prepared, input: &[Instance]) -> Result<()> {
        ensure!(
            self.funicular_ready(s) && input.len() <= PARTS,
            "funicular actual prepared owner/capacity"
        );
        for (n, i) in input.iter().enumerate() {
            let page = s
                .metadata
                .pages
                .get(i.page)
                .filter(|p| p.car == i.car)
                .context("actual funicular page")?;
            ensure!(
                input[..n]
                    .iter()
                    .all(|j| j.car != i.car || s.metadata.pages[j.page].kind != page.kind),
                "duplicate funicular actual body"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            ensure!(
                m.is_finite() && m.determinant() > 0.01 && m.inverse().is_finite(),
                "finite Source funicular normal frame"
            );
        }
        let f = self.funicular.as_mut().unwrap();
        if f.input == input {
            return Ok(());
        }
        f.rows.clear();
        f.draws.clear();
        let mut actors = [false; 3];
        let mut close = 0;
        for i in input {
            let page = &s.metadata.pages[i.page];
            actors[i.car] = true;
            close += usize::from(page.close);
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            let role = if page.kind == "frame" {
                4.
            } else if s.metadata.lines[s.cars[i.car].line].spec.ticket {
                1.
            } else {
                0.
            };
            let mut group = |start: u32, count: u32, glass: bool| {
                let row = f.rows.len() as u32;
                f.rows.push(Packed {
                    model: m.as_mat4().to_cols_array_2d(),
                    normal: m.inverse().transpose().as_mat4().to_cols_array_2d(),
                    control: [
                        if glass {
                            if role == 1. { 2. } else { 3. }
                        } else {
                            role
                        },
                        0.,
                        0.,
                        0.,
                    ],
                });
                f.draws.push(Draw {
                    indices: (page.index_offset as u32 + start)
                        ..(page.index_offset as u32 + start + count),
                    base: page.vertex_offset as i32,
                    row,
                    glass,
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
        ensure!(f.rows.len() <= ROWS, "funicular fixed material rows");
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
            .context("funicular publication sequence")?;
        f.status.parts = input.len();
        f.status.actors = actors.into_iter().filter(|v| *v).count();
        f.status.close = close;
        f.status.draws = f.draws.len();
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Funicular, input.iter().map(|i| {
            let page = &s.metadata.pages[i.page];
            crate::dlss_nr::Actor::from_world(i.car as u64, usize::from(page.kind == "frame"), i.model, page.bounds)
        }));
        Ok(())
    }
}
