//! Authentic kind0 geometry through the existing furniture material/instance bank.
crate::antialiasing::visit::fields!(ReadyBenches; shared);
use crate::{
    CameraUniform, Renderer,
    diagnostics::DrawStats,
    furniture_bins::{MAX_INSTANCES, MAX_TILES, bench_materials::BenchMaterials, bollard, solids},
};
use anyhow::{Context as _, Result, ensure};
use sop_core::Camera;
use sop_world::models::furniture_solids::{ALL, Family, GPU_BYTES};
use sop_world::{
    models::{ModelIdentity, furniture_benches::PreparedBenches},
    native_benches::{Receipt, RigidPose},
    native_bins::Catalogue,
    streaming::Ticket,
};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
pub const OWNED_GPU_BYTES: u64 = GPU_BYTES + bollard::EXTRA_BYTES as u64;
const MAX_CANDIDATES: usize = 65536;
#[derive(Clone, Copy)]
pub struct TileView<'a> {
    pub ticket: Ticket,
    pub receipt: &'a Arc<Receipt>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub families: [u32; ALL.len()],
    pub candidates: usize,
    pub culled: usize,
    pub tiles: usize,
    pub street: bool,
    pub rigid: usize,
    pub first_instance: usize,
    pub rows: [u32; 8],
    /// What the street props' bank draws of these families, by model and level.
    #[serde(skip)]
    pub(crate) solids: solids::Counts,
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
    groups: Vec<u8>,
    catalogue: Option<Arc<Catalogue>>,
    status: Status,
    camera: Option<CameraUniform>,
    prefix_overlapped: bool,
    wear: f32,
}
impl Frame {
    fn new() -> Self {
        Self {
            pins: Vec::with_capacity(MAX_TILES),
            next_pins: Vec::with_capacity(MAX_TILES),
            ids: Vec::with_capacity(MAX_CANDIDATES),
            next: Vec::with_capacity(MAX_INSTANCES),
            groups: Vec::with_capacity(MAX_INSTANCES),
            catalogue: None,
            status: Default::default(),
            camera: None,
            prefix_overlapped: false,
            wear: 0.,
        }
    }
    fn clear(&mut self) {
        self.pins.clear();
        self.next_pins.clear();
        self.ids.clear();
        self.next.clear();
        self.groups.clear();
        self.catalogue = None;
        self.status = Default::default();
        self.camera = None;
    }
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + (self.pins.capacity() + self.next_pins.capacity()) * size_of::<Pin>()
            + self.ids.capacity() * 4
            + self.next.capacity() * 64 + self.groups.capacity()
    }
    fn can_reuse_standing(&self, camera: &CameraUniform, street: bool, first: usize) -> bool {
        !self.prefix_overlapped
            && self.status.rigid == 0
            && self.status.street == street
            && self.status.first_instance == first
            && self.camera.as_ref().is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(camera))
            && self.pins.len() == self.next_pins.len()
            && self.pins.iter().zip(&self.next_pins).all(|(a, b)| {
                a.ticket == b.ticket && Arc::ptr_eq(&a.receipt, &b.receipt)
            })
    }
    fn push(
        &mut self,
        row: u32,
        family: Family,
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
        self.groups.push(family as u8);
        status.families[family as usize] += 1;
        self.next.push(model);
        status.visible += 1;
        Ok(())
    }
}
pub struct ReadyBenches {
    source: ModelIdentity,
    shared: BenchMaterials,
    vertices: [[wgpu::Buffer; ALL.len()]; 2],
    frame: Frame,
}
impl ReadyBenches {
    pub fn owns(&self, model: &PreparedBenches) -> bool {
        model.owns(&self.source)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.iter().flatten().map(wgpu::Buffer::size).sum()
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
    pub(crate) fn bin_prefix_written(&mut self, count: usize) {
        // A failed bench transaction may leave several bin writes between
        // publications. A later shorter prefix cannot restore overwritten rows.
        self.frame.prefix_overlapped |= count > self.frame.status.first_instance;
    }
    pub(crate) fn retire(&mut self, ticket: Ticket) {
        if self.frame.pins.iter().any(|p| p.ticket == ticket) {
            self.clear();
        }
    }
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        self.draw_groups(pass,stats,false);
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        self.draw_groups(pass,stats,true);
    }
    fn draw_groups<'a>(&'a self, pass:&mut wgpu::RenderPass<'a>, stats:&mut DrawStats, shadow:bool) {
        let s=self.frame.status;
        let mut start=s.first_instance as u32;
        for (family,count) in ALL.into_iter().zip(s.families) {
            if count==0 { continue; }
            if solids::models(family).is_some() { start+=count; continue; }
            let vertices=&self.vertices[usize::from(!s.street)][family as usize];
            if shadow {
                self.shared.draw_sun_shadow(pass, s.street, vertices, start, count);
            } else {
                self.shared.draw(pass, s.street, vertices, start, count,family==Family::PosterCase);
            }
            start+=count;
            stats.actor_draws+=1;
            stats.furniture_bench_draws+=1;
            stats.furniture_bench_instances+=u64::from(count);
            let stride = if s.street { 44 } else { 36 };
            stats.triangles += vertices.size() / (3 * stride) * u64::from(count);
        }
    }
}

// One contiguous pose upload shared by both passes. Only visible poses
// participate, and the per-family counts are private to the candidate.
fn group_poses<T>(counts:[u32;ALL.len()], groups:&mut [u8], poses:&mut [T]) {
    let mut starts=[0usize;ALL.len()];
    let mut end=0;
    for (start,n) in starts.iter_mut().zip(counts) {
        *start=end;
        end+=n as usize;
    }
    debug_assert_eq!(end,poses.len());
    let ends=std::array::from_fn::<_,{ALL.len()},_>(|i| starts[i]+counts[i] as usize);
    for (i,end) in ends.into_iter().enumerate() {
        while starts[i]<end {
            let at=starts[i];
            let slot=groups[at] as usize;
            groups.swap(at,starts[slot]);
            poses.swap(at,starts[slot]);
            starts[slot]+=1;
        }
    }
}

#[test]
fn standing_benches_require_the_same_view_and_intact_shared_pose_range() {
    let mut f = Frame::new();
    let mut camera = CameraUniform {
        view_projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
        eye: [0., 1., 0., 1.],
    };
    f.status.street = true;
    f.status.first_instance = 3;
    assert!(!f.can_reuse_standing(&camera, true, 3));
    f.camera = Some(camera);
    assert!(f.can_reuse_standing(&camera, true, 3));
    assert!(!f.can_reuse_standing(&camera, false, 3));
    assert!(!f.can_reuse_standing(&camera, true, 2));
    f.prefix_overlapped = true;
    assert!(!f.can_reuse_standing(&camera, true, 3));
    f.prefix_overlapped = false;
    f.status.rigid = 1;
    assert!(!f.can_reuse_standing(&camera, true, 3));
    f.status.rigid = 0;
    camera.view_projection[3][0] = 0.00001;
    assert!(!f.can_reuse_standing(&camera, true, 3));
}

#[test]
fn grouping_preserves_each_visible_pose_including_sparse_and_full_frames() {
    for n in [0,1,7,37,MAX_INSTANCES] {
        let kind=|i:usize| ((i*17+i/5+3)%ALL.len()) as u8;
        let mut counts=[0u32;ALL.len()];
        let mut groups=(0..n).map(kind).collect::<Vec<_>>();
        for &g in &groups {counts[g as usize]+=1;}
        let mut poses=(0..n).collect::<Vec<_>>();
        group_poses(counts,&mut groups,&mut poses);
        assert!(groups.is_sorted());
        assert!(groups.iter().zip(&poses).all(|(&g,&i)|g==kind(i)));
        poses.sort_unstable();
        assert!(poses.into_iter().eq(0..n));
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
        frame.prefix_overlapped = false;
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
            b.frame.groups.clear();
        }
    }
}

impl Renderer {
    pub async fn prepare_furniture_benches(&self, model: &PreparedBenches) -> Result<ReadyBenches> {
        self.poll_device_loss()?;
        ensure!(
            model.street().len() == 3252 && model.overview().len() == 324,
            "complete authentic bench model required"
        );
        let shared = self.bench_materials()?;
        let frame = Frame::new();
        let bollard = bollard::street(model)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = [true,false].map(|street| ALL.map(|family| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source solid furniture"),
                contents: if street && family == Family::Bollard { &bollard } else { family.bytes(model,street) },
                usage: wgpu::BufferUsages::VERTEX,
            })
        }));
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
            rigid.len() <= sop_world::native_benches::MAX_RIGID_ROWS && wear.is_finite() && (0. ..=1.).contains(&wear),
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
        frame.groups.clear();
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
        let mut receipts = [None; MAX_TILES];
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
            receipts[status.tiles] = Some(t.receipt);
            frame.next_pins.push(Pin {
                ticket: t.ticket,
                receipt: t.receipt.clone(),
            });
            status.tiles += 1;
        }
        if rigid.is_empty() && frame.can_reuse_standing(&camera, street, first_instance) {
            let status = frame.status;
            self.poll_device_loss()?;
            return Ok(PreparedFrame {
                renderer: self,
                camera,
                status,
                owner,
                wear,
                published: false,
            });
        }
        let eye = glam::Vec3::from_slice(&camera.eye);
        for receipt in receipts[..status.tiles].iter().flatten().copied() {
            let edition = receipt.poster_edition();
            for i in receipt.instances() {
                if let Some(p) = rigid.iter().find(|p| p.source().row() == i.row) {
                    ensure!(
                        p.source().ticket().tile == receipt.tile()
                            && p.source().source_digest() == receipt.source_digest(),
                        "bench rigid changed original source"
                    );
                    continue;
                }
                let before=frame.next.len();
                frame.push(
                    i.row,
                    i.family,
                    bytemuck::cast(i.matrix),
                    solids::bounds(i.family).unwrap_or_else(||model.bounds(i.family,street)),
                    clip,
                    &mut status,
                )?;
                if let Some(m)=frame.next.get_mut(before) && solids::mark(m,i.family,i.row,eye,street) {
                } else if street && let Some(m)=frame.next.get_mut(before){
                    m[0][3]=i.family.kind() as u8 as f32;
                    if i.family==Family::PosterCase {m[1][3]=edition as f32;}
                }
            }
        }
        for p in rigid {
            let m = p.model().map(|c| c.map(|v| v as f32));
            let before=frame.next.len();
            frame.push(
                p.source().row(),
                p.source().family(),
                m,
                solids::bounds(p.source().family()).unwrap_or_else(||model.bounds(p.source().family(),street)),
                clip,
                &mut status,
            )?;
            if let Some(m)=frame.next.get_mut(before) && solids::mark(m,p.source().family(),p.source().row(),eye,street) {
            } else if street && let Some(m)=frame.next.get_mut(before){
                let family=p.source().family();
                m[0][3]=family.kind() as u8 as f32;
                if family==Family::PosterCase {m[1][3]=p.source().poster_edition as f32;}
            }
            status.rigid += 1;
        }
        group_poses(status.families, &mut frame.groups, &mut frame.next);
        status.solids = solids::sort(status.families, &mut frame.next);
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
