//! Retained Source underground.ts earth/tunnels/virtual train. No gameplay clock,
//! actor ID, vehicle movement or terrain fallback is owned by this renderer.
crate::antialiasing::visit::fields!(ReadyMetroRide; tunnel, train, earth_pipeline; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::metro_trip::{DEPTH, HOLE, Picture, TRAIN};
use sop_world::models::{
    ModelIdentity,
    metro_ride::{PreparedMetroRide, Vertex},
};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
#[derive(Clone, Copy)]
pub struct Frame {
    pub picture: Picture,
    pub rail: Option<sop_core::rail_ride::View>,
    pub ground: f64,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    dig: [f32; 4],
    base: [f32; 4],
    models: [[[f32; 4]; 4]; TRAIN],
    flags: [u32; 4],
    portals: [[f32; 4]; sop_core::rail_ride::TUNNELS],
}
fn pack(source: &PreparedMetroRide, frame: Frame) -> Result<Packed> {
    let f = frame.picture;
    ensure!(
        f.line < source.lines().len() && frame.ground.is_finite() && frame.ground.abs() <= 1e6,
        "Metro frame terrain/line"
    );
    ensure!(
        [
            f.x,
            f.y,
            f.angle,
            f.distance,
            f.velocity,
            f.cruise,
            f.direction
        ]
        .into_iter()
        .all(|n| n.is_finite() && n.abs() <= 1e7)
            && f.train.is_none_or(|d| d.is_finite() && d.abs() <= 1e7)
            && (f.direction == 1. || f.direction == -1.),
        "Metro finite picture"
    );
    let mut models = [glam::Mat4::IDENTITY.to_cols_array_2d(); TRAIN];
    ensure!(source.network().lines()[f.line].rail.is_some()==frame.rail.is_some(), "rail picture mismatch");
    let mut visible = 0u32;
    let mut open = 0u32;
    let mut portals = [[0.;4];sop_core::rail_ride::TUNNELS];
    let deep = frame.rail.is_none_or(|v|v.deep);
    if let Some(view) = frame.rail {
        for (pair, [a,b]) in portals.iter_mut().zip(view.portals) {
            ensure!(a.abs()<=1e6 && b.abs()<=1e6, "rail portal");
            *pair = [a as f32,b as f32,0.,0.];
        }
        for (i,pose) in view.cars.into_iter().enumerate() {
            let Some(p)=pose else {continue};
            if !deep && !p.open {continue}
            ensure!(p.position.into_iter().all(|v|v.abs()<=1e7) && p.angle.is_finite() && p.pitch.is_finite(),"rail pose");
            visible |= 1<<i;
            open |= u32::from(p.open)<<i;
            models[i]=(glam::DMat4::from_translation(glam::DVec3::from_array(p.position))
                *glam::DMat4::from_rotation_y(p.angle)*glam::DMat4::from_rotation_z(p.pitch))
                .as_mat4().to_cols_array_2d();
        }
    } else if f.train.is_some() {
        visible=(1<<TRAIN)-1;
        for (i, m) in models.iter_mut().enumerate() {
            let p = f.car(&source.network().lines()[f.line].track, i)?;
            *m = (glam::DMat4::from_translation(glam::dvec3(
                p.x,
                frame.ground - DEPTH + 0.35,
                -p.y,
            )) * glam::DMat4::from_rotation_y(p.angle))
            .as_mat4()
            .to_cols_array_2d();
        }
    }
    Ok(Packed {
        dig: [f.x as f32, -f.y as f32, HOLE as f32, 0.],
        base: [(frame.ground - DEPTH) as f32, 0., 0., 0.],
        models,
        flags: [visible, u32::from(frame.rail.is_some()), open, u32::from(deep)],
        portals,
    })
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub line: Option<usize>,
    pub train_instances: usize,
    pub vertices: usize,
    pub gpu_bytes: u64,
}
struct Mesh {
    buffer: wgpu::Buffer,
    count: u32,
}
struct Line {
    tunnels: Option<Mesh>,
    rail: bool,
    train: Mesh,
}
/// Exact same retained virtual-train picture, prepared without a host borrow.
pub struct MetroRideRequest{context:crate::metro_prepare::Preparation,source:Arc<PreparedMetroRide>}
#[derive(Clone,Copy,Debug)]
pub struct PreparationBytes{pub candidate_cpu:usize,pub resident_gpu:u64,pub initial_queue_gpu:u64,pub recurring_queue_gpu:u64}
pub fn preparation_bytes(source:&PreparedMetroRide)->Result<PreparationBytes>{
    ensure!(source.retained_bytes()<=sop_world::models::metro_ride::MAX_BYTES,"Metro CPU bank limit");
    let vertices=source.earth().len()+source.lines().iter().map(|l|l.tunnels.len()+l.train.len()).sum::<usize>();
    let geometry=vertices.checked_mul(size_of::<Vertex>()).context("Metro actual GPU geometry quote")? as u64;
    Ok(PreparationBytes{candidate_cpu:size_of::<MetroRideRequest>()+size_of::<ReadyMetroRide>()+source.lines().len()*size_of::<Line>(),resident_gpu:geometry+size_of::<Packed>() as u64,initial_queue_gpu:geometry,recurring_queue_gpu:size_of::<Packed>() as u64})
}
pub struct ReadyMetroRide {
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    lines: Vec<Line>,
    earth: Mesh,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    tunnel: crate::antialiasing::Pipeline,
    train: crate::antialiasing::Pipeline,
    earth_pipeline: crate::antialiasing::Pipeline,
    visible: u32,
    deep: bool,
    status: Status,
    acknowledged:wgpu::Queue,
}
/// A live immutable Renderer borrow authenticates installed asset/scene/device.
/// No caller-supplied readiness bool can construct this acceptance proof.
pub struct Admission<'a> {
    bank: &'a ReadyMetroRide,
}
impl Admission<'_> {
    pub fn check(&self, source: &PreparedMetroRide) -> Result<()> {
        ensure!(
            self.bank.asset.same_asset(&source.identity()),
            "Metro admission asset identity"
        );
        Ok(())
    }
}
impl ReadyMetroRide {
    pub fn acknowledges(&self,queue:&wgpu::Queue)->bool{self.acknowledged==*queue}
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let s = r
            .source_scene
            .as_ref()
            .context("Metro Source scene missing")?;
        r.check_source_owner(s)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, s.city_token())
                && s.profile() == SourceProfile::BaseLightingAtmosphereNoPost
                && s.sample_count() == self.samples,
            "Metro renderer/scene ownership"
        );
        Ok(())
    }
    pub(crate) fn active(&self) -> bool {
        self.status.line.is_some()
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        let Some(line) = self.status.line else {
            return;
        };
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, &self.empty, &[]);
        p.set_bind_group(3, shared, &[]);
        let mut triangles = 0;
        let mut draws = 0;
        let geometry = &self.lines[line];
        if self.deep {
            p.set_pipeline(&self.earth_pipeline);
            p.set_vertex_buffer(0, self.earth.buffer.slice(..));
            p.draw(0..self.earth.count, 0..1);
            triangles += u64::from(self.earth.count)/3;
            draws += 1;
            if let Some(t) = &geometry.tunnels {
                p.set_pipeline(&self.tunnel);
                p.set_vertex_buffer(0, t.buffer.slice(..));
                p.draw(0..t.count, 0..1);
                triangles += u64::from(t.count)/3;
                draws += 1;
            }
        }
        if self.visible != 0 {
            p.set_pipeline(&self.train);
            p.set_vertex_buffer(0, geometry.train.buffer.slice(..));
            if geometry.rail {
                let mut start = 0;
                for (i,boxes) in (0u32..).zip([9,8,9]) {
                    let end = start+36*boxes;
                    if self.visible & (1<<i) != 0 {
                        p.draw(start..end,i..i+1);
                        triangles += u64::from(end-start)/3;
                        draws += 1;
                    }
                    start = end;
                }
            } else {
                p.draw(0..geometry.train.count, 0..TRAIN as u32);
                triangles += u64::from(geometry.train.count) * TRAIN as u64 / 3;
                draws += 1;
            }
        }
        stats.actor_draws += draws;
        stats.metro_ride_draws += draws;
        stats.metro_train_instances += self.status.train_instances as u64;
        stats.triangles += triangles;
        stats.metro_ride_triangles += triangles;
    }
}
pub fn shader() -> Result<String> {
    let base = source_shaders::atmosphere_shader(Family::World)?;
    let at = base
        .find("@vertex fn vs_main")
        .context("Metro Source vertex seam")?;
    Ok(format!(
        "{}\n{}",
        &base[..at],
        include_str!("metro_ride.wgsl")
    ))
}
fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    vertex: &str,
    fragment: &str,
    samples: u32,
    earth: bool,
) -> crate::antialiasing::Pipeline {
    const ATTR: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
    crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source underground retained pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(if earth {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::LessEqual
                }),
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
impl MetroRideRequest{
    pub async fn run(self)->Result<ReadyMetroRide>{prepare(self.context,&self.source).await}
}
async fn prepare(context:crate::metro_prepare::Preparation,source:&PreparedMetroRide)->Result<ReadyMetroRide>{
    preparation_bytes(source)?;
    context.loss.poll_and_check(&context.device,&context.lighting)?;
    let scene=context.scene.as_ref().context("Metro needs genuine Source scene")?;
    ensure!(scene.profile==SourceProfile::BaseLightingAtmosphereNoPost,"Metro needs actual coherent atmosphere/NOISE");
    let shared=context.shared.as_ref().context("Metro actual atmosphere layout")?;
        let oom = context.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = context.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mesh = |v: &[Vertex]| Mesh {
            buffer: context.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actual Source underground geometry"),
                    contents: bytemuck::cast_slice(v),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            count: v.len() as u32,
        };
        let lines = source
            .lines()
            .iter()
            .map(|l| Line {
                tunnels: (!l.tunnels.is_empty()).then(||mesh(&l.tunnels)),
                rail: l.train.len()==sop_world::models::metro_ride::RAIL_VERTICES,
                train: mesh(&l.train),
            })
            .collect::<Vec<_>>();
        let earth = mesh(source.earth());
        let uniform = context.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained Source Metro picture"),
            size: size_of::<Packed>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = context.device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Metro picture uniform"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(size_of::<Packed>() as u64),
                    },
                    count: None,
                }],
            });
        let bind = context.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Metro picture"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let empty_layout = context.device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Metro unused group"),
                entries: &[],
            });
        let empty = context.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Metro unused group"),
            layout: &empty_layout,
            entries: &[],
        });
        let layout = context.device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Metro coherent Source layout"),
                bind_group_layouts: &[
                    Some(&context.camera),
                    Some(&frame_layout),
                    Some(&empty_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&context.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source underground earth/tunnel/train"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },context.shadows);
        use crate::antialiasing::street_variants;
        let ([tunnel, train, earth_pipeline], workers) = street_variants::prepare_on(
            &context.adapter, &context.device,
            |slot| {
                let (vs, fs, earth) = [
                    ("vs_tunnel", "fs_tunnel", false),
                    ("vs_train", "fs_train", false),
                    ("vs_earth", "fs_earth", true),
                ][slot];
                pipeline(&context.device, &module, &layout, vs, fs, scene.samples, earth)
            },
            street_variants::pop,
        );
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = context.queue.submit([]);
        context.acknowledged(submission,"Metro GPU preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for check in workers {
            check.await?;
        }
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("Metro GPU preparation: {e}");
        }
        context.loss
            .poll_and_check(&context.device, &context.lighting)?;
        let bytes = uniform.size()
            + earth.buffer.size()
            + lines
                .iter()
                .map(|l| l.tunnels.as_ref().map_or(0,|t|t.buffer.size()) + l.train.buffer.size())
                .sum::<u64>();
        let vertices = earth.count as usize
            + lines
                .iter()
                .map(|l| (l.tunnels.as_ref().map_or(0,|t|t.count) + l.train.count) as usize)
                .sum::<usize>();
        Ok(ReadyMetroRide {
            asset: source.identity(),
            renderer: context.renderer.clone(),
            generation: context.generation,
            scene: scene.token.clone(),
            samples: scene.samples,
            lines,
            earth,
            uniform,
            bind,
            empty,
            tunnel,
            train,
            earth_pipeline,
            visible: 0,
            deep: false,
            status: Status {
                gpu_bytes: bytes,
                vertices,
                ..Default::default()
            },
            acknowledged:context.queue.clone(),
        })
    }
impl Renderer {
    pub fn request_metro_ride(&self,source:Arc<PreparedMetroRide>)->Result<MetroRideRequest>{
        preparation_bytes(&source)?;
        let context=crate::metro_prepare::Preparation::new(self)?;
        ensure!(context.scene.as_ref().is_some_and(|s|s.profile==SourceProfile::BaseLightingAtmosphereNoPost),"Metro needs actual coherent atmosphere/NOISE");
        Ok(MetroRideRequest{context,source})
    }
    pub async fn prepare_metro_ride(&self,source:&PreparedMetroRide)->Result<ReadyMetroRide>{
        let ready=prepare(crate::metro_prepare::Preparation::new(self)?,source).await?;ready.check(self)?;Ok(ready)
    }
    pub fn install_metro_ride(
        &mut self,
        ready: ReadyMetroRide,
        source: &PreparedMetroRide,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(
            ready.asset.same_asset(&source.identity()),
            "Metro installed asset mismatch"
        );
        self.metro_ride = Some(ready);
        Ok(())
    }
    pub fn metro_ride_admission<'a>(&'a self, source: &PreparedMetroRide) -> Result<Admission<'a>> {
        let bank = self
            .metro_ride
            .as_ref()
            .context("Metro GPU bank unavailable")?;
        bank.check(self)?;
        ensure!(
            bank.asset.same_asset(&source.identity()),
            "Metro GPU asset mismatch"
        );
        Ok(Admission { bank })
    }
    pub fn update_metro_ride(
        &mut self,
        source: &PreparedMetroRide,
        frame: Option<Frame>,
    ) -> Result<()> {
        let packed = frame.map(|f| pack(source, f)).transpose()?;
        self.metro_ride_admission(source)?;
        let bank = self.metro_ride.as_mut().unwrap();
        if let Some(p) = packed {
            self.queue
                .write_buffer(&bank.uniform, 0, bytemuck::bytes_of(&p));
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += size_of::<Packed>() as u64;
                u.1 += 1;
            }
        }
        bank.status.line = frame.map(|f| f.picture.line);
        bank.visible = packed.map_or(0,|p|p.flags[0]);
        bank.deep = packed.is_some_and(|p|p.flags[3]!=0);
        bank.status.train_instances = bank.visible.count_ones() as usize;
        Ok(())
    }
    pub fn clear_metro_ride(&mut self) {
        if let Some(b) = &mut self.metro_ride {
            b.status.line = None;
            b.status.train_instances = 0;
        }
    }
    pub fn metro_ride_status(&self) -> Option<Status> {
        self.metro_ride
            .as_ref()
            .filter(|b| b.check(self).is_ok())
            .map(|b| b.status)
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn coherent_underground_shader_validates_without_device() {
        let s = super::shader().unwrap();
        let m = wgpu::naga::front::wgsl::parse_str(&s)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        assert_eq!(std::mem::size_of::<super::Packed>(), 432);
    }
}
