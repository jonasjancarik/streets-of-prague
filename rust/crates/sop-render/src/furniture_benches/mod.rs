//! Authentic kind0 geometry through the existing furniture material/instance bank.
#[cfg(not(target_arch="wasm32"))]
crate::antialiasing::visit::fields!(ReadyBenches; shared);
use crate::{
    CameraUniform, Renderer,
    diagnostics::DrawStats,
    furniture_bins::{MAX_INSTANCES, MAX_TILES, bench_materials::BenchMaterials},
};
use anyhow::{Context as _, Result, ensure};
use sop_core::Camera;
use sop_world::{
    models::{ModelIdentity, furniture_benches::PreparedBenches},
    native_benches::{Receipt, RigidPose},
    native_bins::Catalogue,
    streaming::Ticket,
};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
pub const OWNED_GPU_BYTES: u64 = 151584;
const MAX_CANDIDATES: usize = 65536;
#[derive(Clone, Copy)]
pub struct TileView<'a> {
    pub ticket: Ticket,
    pub receipt: &'a Arc<Receipt>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub candidates: usize,
    pub culled: usize,
    pub tiles: usize,
    pub street: bool,
    pub rigid: usize,
    pub first_instance: usize,
    pub rows: [u32; 8],
}
struct Pin {
    ticket: Ticket,
    receipt: Arc<Receipt>,
}
struct Frame {
    pins: Vec<Pin>,
    next_pins: Vec<Pin>,
    ids: Vec<u32>,
    next: Vec<[[f32; 4]; 4]>,
    catalogue: Option<Arc<Catalogue>>,
    status: Status,
    camera: Option<CameraUniform>,
    wear: f32,
}
impl Frame {
    fn new() -> Self {
        Self {
            pins: Vec::with_capacity(MAX_TILES),
            next_pins: Vec::with_capacity(MAX_TILES),
            ids: Vec::with_capacity(MAX_CANDIDATES),
            next: Vec::with_capacity(MAX_INSTANCES),
            catalogue: None,
            status: Default::default(),
            camera: None,
            wear: 0.,
        }
    }
    fn clear(&mut self) {
        self.pins.clear();
        self.next_pins.clear();
        self.ids.clear();
        self.next.clear();
        self.catalogue = None;
        self.status = Default::default();
        self.camera = None;
    }
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + (self.pins.capacity() + self.next_pins.capacity()) * size_of::<Pin>()
            + self.ids.capacity() * 4
            + self.next.capacity() * 64
    }
    fn push(
        &mut self,
        row: u32,
        model: [[f32; 4]; 4],
        bounds: [[f32; 3]; 2],
        clip: glam::Mat4,
        status: &mut Status,
    ) -> Result<()> {
        ensure!(
            self.ids.len() < MAX_CANDIDATES,
            "bench actual candidate bound"
        );
        self.ids.push(row);
        status.candidates += 1;
        let matrix = crate::city_cycles::affine(model)?;
        if !crate::city_cars::visible(bounds, clip * matrix) {
            status.culled += 1;
            return Ok(());
        }
        ensure!(
            status.first_instance + self.next.len() < MAX_INSTANCES,
            "complete visible furniture family exceeds1024"
        );
        if status.visible < 8 {
            status.rows[status.visible] = row;
        }
        self.next.push(model);
        status.visible += 1;
        Ok(())
    }
}
pub struct ReadyBenches {
    source: ModelIdentity,
    shared: BenchMaterials,
    vertices: [wgpu::Buffer; 2],
    bounds: [[[f32; 3]; 2]; 2],
    frame: Frame,
}
impl ReadyBenches {
    pub fn owns(&self, model: &PreparedBenches) -> bool {
        model.owns(&self.source)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.iter().map(wgpu::Buffer::size).sum()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>() + self.frame.bytes()
    }
    pub fn status(&self) -> Status {
        self.frame.status
    }
    pub(crate) fn clear(&mut self) {
        self.frame.clear();
    }
    pub(crate) fn retire(&mut self, ticket: Ticket) {
        if self.frame.pins.iter().any(|p| p.ticket == ticket) {
            self.clear();
        }
    }
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        let s = self.frame.status;
        if s.visible == 0 {
            return;
        }
        self.shared.draw(
            pass,
            s.street,
            &self.vertices[usize::from(!s.street)],
            s.first_instance as u32,
            s.visible as u32,
        );
        stats.actor_draws += 1;
        stats.furniture_bench_draws += 1;
        stats.furniture_bench_instances += s.visible as u64;
        stats.triangles += (if s.street { 1060 } else { 108 }) * s.visible as u64;
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        let s = self.frame.status;
        if s.visible == 0 {
            return;
        }
        self.shared.draw_sun_shadow(
            pass,
            s.street,
            &self.vertices[usize::from(!s.street)],
            s.first_instance as u32,
            s.visible as u32,
        );
        stats.actor_draws += 1;
        stats.furniture_bench_draws += 1;
        stats.furniture_bench_instances += s.visible as u64;
        stats.triangles += (if s.street { 1060 } else { 108 }) * s.visible as u64;
    }
}

/// Exclusive draw publication after the adjacent Scene admission. Preparation
/// never changes shared GPU matrices or the currently drawn frame.
pub struct PreparedFrame<'a> {
    renderer: &'a mut Renderer,
    camera: CameraUniform,
    status: Status,
    owner: Option<Arc<Catalogue>>,
    wear: f32,
    published: bool,
}
impl PreparedFrame<'_> {
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn publish(mut self) -> Status {
        let r = &mut self.renderer;
        let bank = r.furniture_benches.as_mut().unwrap();
        let frame = &mut bank.frame;
        bank.shared
            .upload_prechecked(&r.queue, self.status.first_instance, &frame.next);
        if r.profiling && !frame.next.is_empty() {
            let mut u = r.uploads.lock().unwrap();
            u.0 += (frame.next.len() * 64) as u64;
            u.1 += 1;
        }
        std::mem::swap(&mut frame.pins, &mut frame.next_pins);
        frame.next_pins.clear();
        frame.status = self.status;
        frame.catalogue = self.owner.take();
        frame.camera = Some(self.camera);
        frame.wear = self.wear;
        self.published = true;
        self.status
    }
}
impl Drop for PreparedFrame<'_> {
    fn drop(&mut self) {
        if !self.published
            && let Some(b) = &mut self.renderer.furniture_benches
        {
            b.frame.next_pins.clear();
            b.frame.next.clear();
        }
    }
}

impl Renderer {
    pub async fn prepare_furniture_benches(&self, model: &PreparedBenches) -> Result<ReadyBenches> {
        self.poll_device_loss()?;
        ensure!(
            model.street().len() == 3180 && model.overview().len() == 324,
            "complete authentic bench model required"
        );
        let shared = self.bench_materials()?;
        let mut bounds = [[[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]; 2];
        for (i, points) in [
            model
                .street()
                .iter()
                .map(|v| v.position)
                .collect::<Vec<_>>(),
            model
                .overview()
                .iter()
                .map(|v| v.position)
                .collect::<Vec<_>>(),
        ]
        .into_iter()
        .enumerate()
        {
            for p in points {
                for k in 0..3 {
                    bounds[i][0][k] = bounds[i][0][k].min(p[k]);
                    bounds[i][1][k] = bounds[i][1][k].max(p[k]);
                }
            }
        }
        let frame = Frame::new();
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = [
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Source bench street44"),
                    contents: bytemuck::cast_slice(model.street()),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Source bench overhead36"),
                    contents: bytemuck::cast_slice(model.overview()),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
        ];
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "bench model GPU preparation failed: {validation:?} {oom:?}"
        );
        self.poll_device_loss()?;
        shared.check(self)?;
        let ready = ReadyBenches {
            source: model.identity(),
            shared,
            vertices,
            bounds,
            frame,
        };
        ensure!(
            ready.buffer_bytes() == OWNED_GPU_BYTES,
            "actual bench vertex buffer charge"
        );
        Ok(ready)
    }
    pub fn install_furniture_benches(
        &mut self,
        model: &PreparedBenches,
        ready: ReadyBenches,
    ) -> Result<()> {
        ready.shared.check(self)?;
        ensure!(ready.owns(model), "bench prepared model owner");
        self.furniture_benches = Some(ready);
        Ok(())
    }
    pub fn furniture_benches_ready(&self, model: &PreparedBenches) -> bool {
        self.furniture_benches
            .as_ref()
            .is_some_and(|b| b.owns(model) && b.shared.check(self).is_ok())
    }
    pub fn furniture_bench_status(&self) -> Status {
        self.furniture_benches
            .as_ref()
            .map_or_else(Default::default, ReadyBenches::status)
    }
    pub fn retained_furniture_bench_buffer_bytes(&self) -> u64 {
        self.furniture_benches
            .as_ref()
            .map_or(0, ReadyBenches::buffer_bytes)
    }
    pub fn retained_furniture_bench_cpu_bytes(&self) -> usize {
        self.furniture_benches
            .as_ref()
            .map_or(0, ReadyBenches::retained_cpu_bytes)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual shared furniture frame/source/mapped and rigid owners"
    )]
    pub fn prepare_bench_frame<'r, 'a>(
        &'r mut self,
        model: &PreparedBenches,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        tiles: impl IntoIterator<Item = TileView<'a>>,
        rigid: &[RigidPose<'_>],
    ) -> Result<PreparedFrame<'r>> {
        ensure!(
            rigid.len() <= 32 && wear.is_finite() && (0. ..=1.).contains(&wear),
            "bench actual rigid/view bounds"
        );
        let checked = crate::formed_sedan::Frame::new(camera, aspect, 0., 0.)?;
        let camera = *checked.camera();
        let shared = &self
            .furniture_benches
            .as_ref()
            .context("bench kit absent")?
            .shared;
        let first_instance = shared.frame(self, &camera, street, wear)?;
        ensure!(
            self.furniture_benches.as_ref().unwrap().owns(model),
            "bench current model source"
        );
        let pages = &self.pages;
        let bank = self.furniture_benches.as_mut().unwrap();
        let frame = &mut bank.frame;
        let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection);
        frame.next.clear();
        frame.next_pins.clear();
        frame.ids.clear();
        let mut status = Status {
            street,
            first_instance,
            ..Default::default()
        };
        let mut owner = frame.catalogue.clone();
        for p in rigid {
            ensure!(p.source().owns_model(model), "bench rigid model provenance");
            if let Some(c) = &owner {
                ensure!(
                    Arc::ptr_eq(c, p.source().catalogue()),
                    "bench rigid catalogue"
                );
            } else {
                owner = Some(p.source().catalogue().clone());
            }
        }
        for t in tiles {
            ensure!(
                frame.next_pins.len() < MAX_TILES
                    && t.ticket.generation > 0
                    && t.ticket.tile == t.receipt.tile()
                    && pages.get(&t.ticket).is_some_and(|p| p.ready),
                "bench committed actual tile/source"
            );
            ensure!(
                frame
                    .next_pins
                    .iter()
                    .all(|p| p.ticket.tile != t.ticket.tile),
                "duplicate bench tile"
            );
            if let Some(c) = &owner {
                ensure!(
                    Arc::ptr_eq(c, t.receipt.catalogue()),
                    "bench foreign catalogue"
                );
            } else {
                owner = Some(t.receipt.catalogue().clone());
            }
            for i in t.receipt.instances() {
                if let Some(p) = rigid.iter().find(|p| p.source().row() == i.row) {
                    ensure!(
                        p.source().ticket().tile == t.ticket.tile
                            && p.source().source_digest() == t.receipt.source_digest(),
                        "bench rigid changed original source"
                    );
                    continue;
                }
                frame.push(
                    i.row,
                    bytemuck::cast(i.matrix),
                    bank.bounds[usize::from(!street)],
                    clip,
                    &mut status,
                )?;
            }
            frame.next_pins.push(Pin {
                ticket: t.ticket,
                receipt: t.receipt.clone(),
            });
            status.tiles += 1;
        }
        for p in rigid {
            let m = p.model().map(|c| c.map(|v| v as f32));
            frame.push(
                p.source().row(),
                m,
                bank.bounds[usize::from(!street)],
                clip,
                &mut status,
            )?;
            status.rigid += 1;
        }
        frame.ids.sort_unstable();
        ensure!(
            frame.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate actual bench row"
        );
        ensure!(
            first_instance + frame.next.len() <= MAX_INSTANCES,
            "complete shared furniture extent"
        );
        self.poll_device_loss()?;
        Ok(PreparedFrame {
            renderer: self,
            camera,
            status,
            owner,
            wear,
            published: false,
        })
    }
    pub(crate) fn check_furniture_benches_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(b) = &self.furniture_benches {
            b.shared.check(self)?;
            if b.frame.status.visible > 0 {
                ensure!(
                    b.frame
                        .camera
                        .as_ref()
                        .is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(camera)),
                    "bench frame/camera mismatch"
                );
                ensure!(
                    b.shared
                        .frame(self, camera, b.frame.status.street, b.frame.wear)?
                        == b.frame.status.first_instance,
                    "bench shared matrix offset changed"
                );
                for p in &b.frame.pins {
                    ensure!(
                        p.ticket.tile == p.receipt.tile()
                            && b.frame
                                .catalogue
                                .as_ref()
                                .is_some_and(|c| Arc::ptr_eq(c, p.receipt.catalogue()))
                            && self.pages.get(&p.ticket).is_some_and(|p| p.ready),
                        "bench published standing source retired"
                    );
                }
            }
        }
        Ok(())
    }
}
