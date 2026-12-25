//! Retained original mapped bins, NativeSunHemi, source view LOD and real tile owners.
crate::antialiasing::visit::fields!(ReadyBins; pipelines; owner,samples=>{owner.samples=samples;});
use crate::{
    CameraUniform, Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_core::Camera;
use sop_world::{
    models::{ModelIdentity, furniture_bins::PreparedBins},
    native_bins::{Catalogue, MAX_RIGID_BINS, Receipt, RigidPose},
    streaming::Ticket,
};
use std::{mem::size_of, sync::Arc};
pub(crate) mod bollard;
mod bounds;
mod detail;
mod fittings;
mod gpu;
mod paving;
mod props;
mod rubbish;
mod sheets;
pub(crate) mod solids;
mod street;
pub(crate) mod bench_materials;
#[cfg(test)]
mod tests;
mod textures;
pub use textures::CanonicalBinAtlas;
pub const MAX_INSTANCES: usize = 1024;
pub const MAX_TILES: usize = 64;
const MAX_CANDIDATES: usize = 65536;
pub const OWNED_GPU_BYTES: u64 = street::BUFFER+street::TEXTURES+props::BUFFER+props::TEXTURES+161232 + textures::GPU_BYTES + paving::POSE_BYTES + paving::GPU_BYTES + 16;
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
    pub rows: [u32; 8],
    pub paving_candidates:[usize;2],
    pub paving_visible:[usize;2],
    pub street_visible:usize,
    pub props_visible: u32,
    pub rubbish_visible: [u32; sop_world::native_bins::rubbish::Item::COUNT],
    pub fittings_visible: [u32; 2],
    street_rows:[[u32;22];2],
    pub fixed_candidates:[usize;3],
    pub fixed_visible:[usize;3],
    pub rigid_candidates: usize,
    pub rigid_visible: usize,
}
struct Pin {
    ticket: Ticket,
    receipt: Arc<Receipt>,
    kinds: u64,
    scenery: Option<bounds::Bounds>,
    scenery_hidden: bool,
}
impl Pin {
    // Props and grates keep their transforms for the life of a receipt.
    // Including broken props keeps the bound valid if damage changes.
    fn scenery_bounds(receipt: &Receipt) -> Option<bounds::Bounds> {
        use sop_world::native_bins::street_props::MESHES;
        let grates = receipt.grates().iter().map(|&m| (m, paving::GRATE_BOUNDS));
        let props = receipt.props().iter().map(|p| (p.matrix, MESHES[p.model as usize].bounds));
        bounds::group(grates.chain(props))
    }

    // Mapped rows are in Source order, including across billboard editions.
    // Most kinds are absent on most tiles. Skip their scans entirely.
    fn new(tile: TileView<'_>, previous: Option<&Self>) -> Self {
        const _: () = assert!(sop_world::furniture_placement::KINDS <= 64);
        let (kinds, scenery) = match previous {
            Some(pin) if Arc::ptr_eq(tile.receipt, &pin.receipt) => (pin.kinds, pin.scenery),
            _ => (
                tile.receipt.mapped().iter().fold(0u64, |set, row| set | (1 << row.kind as u32)),
                Self::scenery_bounds(tile.receipt),
            ),
        };
        Self { ticket: tile.ticket, receipt: Arc::clone(tile.receipt), kinds, scenery, scenery_hidden: false }
    }

    fn has(&self, kind: u32) -> bool {
        self.kinds & (1u64 << kind) != 0
    }
}

// These transforms were checked on the accepted immutable receipt. Camera
// movement still requires projecting and clipping their full sheared bounds.
fn fixed_transform(matrix: [f32; 16], accepted: bool) -> Result<glam::Mat4> {
    if accepted {
        Ok(glam::Mat4::from_cols_array(&matrix))
    } else {
        crate::city_cycles::affine(bytemuck::cast(matrix))
    }
}
struct Frame {
    pins: Vec<Pin>,
    next_pins: Vec<Pin>,
    ids: Vec<u32>,
    next: Vec<[[f32; 4]; 4]>,
    paving:Vec<[f32;16]>,
    props: props::Visible,
    catalogue: Option<Arc<Catalogue>>,
    next_catalogue: Option<Arc<Catalogue>>,
    status: Status,
    camera: Option<CameraUniform>,
    options: Option<[f32; 4]>,
    /// The last frame's rows still stand; see `prepare_extras`.
    reused: bool,
    litter: bool,
}
impl Frame {
    fn new() -> Self {
        Self {
            pins: Vec::with_capacity(MAX_TILES),
            next_pins: Vec::with_capacity(MAX_TILES),
            ids: Vec::with_capacity(MAX_CANDIDATES),
            next: Vec::with_capacity(MAX_INSTANCES),
            paving:Vec::with_capacity(paving::CAPACITY),
            props: props::Visible::new(),
            catalogue: None,
            next_catalogue: None,
            status: Status::default(),
            camera: None,
            options: None,
            reused: false,
            litter: false,
        }
    }
    fn clear(&mut self) {
        self.pins.clear();
        self.next_pins.clear();
        self.next.clear();
        self.paving.clear();
        self.ids.clear();
        self.next_catalogue = None;
        self.status = Status::default();
        self.camera = None;
    }
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + (self.pins.capacity() + self.next_pins.capacity()) * size_of::<Pin>()
            + self.ids.capacity() * 4
            + (self.next.capacity()+self.paving.capacity()) * 64
            + self.props.bytes()
    }
    fn push(
        &mut self,
        row: u32,
        model: [[f32; 4]; 4],
        bounds: [[f32; 3]; 2],
        clip: glam::Mat4,
        status: &mut Status,
    ) -> Result<()> {
        ensure!(self.ids.len() < MAX_CANDIDATES, "bin candidate cap");
        let m = crate::city_cycles::affine(model)?;
        ensure!(
            m.y_axis == glam::Vec4::Y
                && m.x_axis.y == 0.
                && m.z_axis.y == 0.
                && (m.x_axis.length_squared() - 1.).abs() < 0.001
                && (m.z_axis.length_squared() - 1.).abs() < 0.001
                && m.x_axis.dot(m.z_axis).abs() < 0.001,
            "bin source unscaled T*Ry required"
        );
        self.push_visible(row, model, m, bounds, clip, status)
    }
    #[allow(clippy::too_many_arguments)]
    fn push_visible(
        &mut self,
        row: u32,
        model: [[f32; 4]; 4],
        m: glam::Mat4,
        bounds: [[f32; 3]; 2],
        clip: glam::Mat4,
        status: &mut Status,
    ) -> Result<()> {
        self.ids.push(row);
        status.candidates += 1;
        if !crate::city_cars::visible(bounds, clip * m) {
            status.culled += 1;
            return Ok(());
        }
        ensure!(self.next.len() < MAX_INSTANCES, "bin visible instance cap");
        if status.visible < 8 {
            status.rows[status.visible] = row;
        }
        self.next.push(model);
        status.visible += 1;
        Ok(())
    }
    fn push_rigid(
        &mut self,
        pose: RigidPose<'_>,
        bounds: [[f32; 3]; 2],
        clip: glam::Mat4,
        status: &mut Status,
    ) -> Result<()> {
        ensure!(self.ids.len() < MAX_CANDIDATES, "bin candidate cap");
        let model = pose.model().map(|p| p.map(|v| v as f32));
        let m = crate::city_cycles::affine(model)?;
        let axes = [
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ];
        ensure!(
            axes.iter().all(|v| (v.length_squared() - 1.).abs() < 0.001)
                && axes[0].dot(axes[1]).abs() < 0.001
                && axes[1].dot(axes[2]).abs() < 0.001
                && axes[0].dot(axes[2]).abs() < 0.001
                && (m.determinant() - 1.).abs() < 0.001,
            "bin packed rigid rotation required"
        );
        let before = status.visible;
        self.push_visible(pose.source().row(), model, m, bounds, clip, status)?;
        status.rigid_candidates += 1;
        status.rigid_visible += status.visible - before;
        Ok(())
    }
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)] // A complete cold-validated view/receipt transaction.
    fn prepare<'a>(
        &mut self,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        bounds: [[f32; 3]; 2],
        tiles: impl IntoIterator<Item = TileView<'a>>,
        page: impl Fn(Ticket) -> bool,
    ) -> Result<(CameraUniform, Status, [f32; 4])> {
        self.prepare_with_rigid(camera, aspect, street, wear, bounds, tiles, page, &[])
    }
    #[allow(clippy::too_many_arguments)]
    fn prepare_with_rigid<'a>(
        &mut self,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        bounds: [[f32; 3]; 2],
        tiles: impl IntoIterator<Item = TileView<'a>>,
        page: impl Fn(Ticket) -> bool,
        rigid: &[RigidPose<'_>],
    ) -> Result<(CameraUniform, Status, [f32; 4])> {
        ensure!(rigid.len() <= MAX_RIGID_BINS, "bin rigid override cap");
        for (i, p) in rigid.iter().enumerate() {
            ensure!(
                !rigid[..i]
                    .iter()
                    .any(|old| old.source().row() == p.source().row()),
                "duplicate rigid bin row"
            );
            if let Some(owner) = self
                .catalogue
                .as_ref()
                .or_else(|| rigid.first().map(|p| p.source().catalogue()))
            {
                ensure!(
                    Arc::ptr_eq(owner, p.source().catalogue()),
                    "rigid bin foreign catalogue"
                );
            }
        }
        ensure!(
            wear.is_finite() && (0. ..=1.).contains(&wear),
            "bin actual source WEAR invalid"
        );
        let checked = crate::formed_sedan::Frame::new(camera, aspect, 0., 0.)?;
        let camera = *checked.camera();
        let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection);
        self.next.clear();
        self.next_pins.clear();
        self.ids.clear();
        self.next_catalogue = None;
        self.reused = false;
        let mut status = Status {
            street,
            ..Default::default()
        };
        let mut receipts = [None; MAX_TILES];
        for t in tiles {
            ensure!(self.next_pins.len() < MAX_TILES, "bin tile view cap");
            ensure!(
                t.ticket.generation > 0 && t.ticket.tile == t.receipt.tile() && page(t.ticket),
                "bin actual committed tile ticket required"
            );
            ensure!(
                self.next_pins
                    .iter()
                    .all(|p| p.ticket.tile != t.ticket.tile),
                "duplicate bin tile view"
            );
            let c = t.receipt.catalogue();
            if let Some(old) = self
                .catalogue
                .as_ref()
                .or_else(|| self.next_pins.first().map(|p| p.receipt.catalogue()))
                .or_else(|| rigid.first().map(|p| p.source().catalogue()))
            {
                ensure!(Arc::ptr_eq(old, c), "bin foreign map/catalogue owner");
            }
            receipts[status.tiles] = Some(t.receipt);
            let mut pin = Pin::new(t, self.pins.get(status.tiles));
            pin.scenery_hidden = pin.scenery.is_some_and(|b| !crate::city_cars::visible(b, clip));
            self.next_pins.push(pin);
            status.tiles += 1;
        }
        let options = [wear, f32::from(street), 0., 0.];
        // Only published receipts can certify immutable rows. A different
        // rigid override set still requires the complete bin ID and pose checks.
        let same_tiles = self.camera.is_some()
            && self.pins.len() == self.next_pins.len()
            && self.pins.iter().zip(&self.next_pins).all(|(a, b)| {
                a.ticket == b.ticket && Arc::ptr_eq(&a.receipt, &b.receipt)
            });
        let static_bins = same_tiles && rigid.is_empty() && self.status.rigid_candidates == 0;
        if static_bins
            && self.status.street == street
            && self.camera.as_ref().is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(&camera))
        {
            self.paving.clear();
            self.reused = true;
            return Ok((camera, self.status, options));
        }
        for receipt in receipts[..status.tiles].iter().flatten().copied() {
            for i in receipt.instances() {
                if let Some(p) = rigid.iter().find(|p| p.source().row() == i.row) {
                    ensure!(
                        p.source().home() == receipt.tile()
                            && p.source().source_digest() == receipt.source_digest(),
                        "rigid bin changed home source"
                    );
                    continue;
                }
                let model = bytemuck::cast(i.matrix);
                if static_bins {
                    let transform = glam::Mat4::from_cols_array(&i.matrix);
                    self.push_visible(i.row, model, transform, bounds, clip, &mut status)?;
                } else {
                    self.push(i.row, model, bounds, clip, &mut status)?;
                }
            }
        }
        for &p in rigid {
            self.push_rigid(p, bounds, clip, &mut status)?;
        }
        if !static_bins {
            self.ids.sort_unstable();
            ensure!(
                self.ids.windows(2).all(|p| p[0] != p[1]),
                "duplicate source bin row"
            );
        }
        if self.catalogue.is_none() {
            self.next_catalogue = self
                .next_pins
                .first()
                .map(|p| p.receipt.catalogue())
                .or_else(|| rigid.first().map(|p| p.source().catalogue()))
                .cloned();
        }
        self.prepare_paving(clip, &mut status, same_tiles)?;
        self.prepare_street(clip, &mut status, same_tiles)?;
        Ok((camera, status, options))
    }
    /// Rows of the pavement bank that this frame leaves as the last one wrote them.
    fn kept(&self) -> usize {
        if self.reused { self.props.first as usize - MAX_INSTANCES } else { 0 }
    }
    /// Litter, fittings and lit adverts follow the mapped rows in the same bank. A camera
    /// standing still keeps all but the adverts, whose screens and light go on changing.
    fn prepare_extras(&mut self, camera: &CameraUniform, clock: [f64; 2], litter: bool, status: &mut Status) {
        if !self.reused {
            if status.street && litter {
                self.prepare_rubbish(camera, status);
            }
            self.prepare_fittings(camera, status);
            self.litter = litter;
        }
        self.prepare_props(camera, clock, status);
    }
    fn publish(&mut self, camera: CameraUniform, status: Status, options: [f32; 4]) {
        std::mem::swap(&mut self.pins, &mut self.next_pins);
        self.next_pins.clear();
        if self.catalogue.is_none() {
            self.catalogue = self.next_catalogue.take();
        }
        self.camera = Some(camera);
        self.status = status;
        self.options = Some(options);
    }
}
pub struct ReadyBins {
    model: ModelIdentity,
    atlas: Arc<()>,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    lighting: Arc<()>,
    profile: SourceProfile,
    samples: u32,
    vertices: [wgpu::Buffer; 2],
    street_bank:street::Bank,
    props_bank: props::Bank,
    paving: [wgpu::Buffer;4],
    poses: wgpu::Buffer,
    options: wgpu::Buffer,
    season: f32,
    pose_bind: wgpu::BindGroup,
    pub(crate) material_bind: wgpu::BindGroup,
    _texture: wgpu::Texture,
    /// Street furniture near and far, props, and their panes.
    pipelines: [crate::sun_shadows::Pipeline; 4],
    bounds: [[[f32; 3]; 2]; 2],
    frame: Frame,
}
impl ReadyBins {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn market_cards(&self, renderer: &Renderer, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, cards: &wgpu::Texture) -> wgpu::BindGroup {
        // Stalls and seating share one pipeline layout. Only the atlas changes.
        self.street_bank.bind(renderer, layout, sampler, cards)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn terrace_layout(&self)->wgpu::BindGroupLayout{
        self.pipelines[0].get_bind_group_layout(2)
    }
    pub fn owns(&self, s: &PreparedBins, a: &CanonicalBinAtlas) -> bool {
        s.owns(&self.model) && Arc::ptr_eq(&self.atlas, &a.owner)
    }
    pub fn sample_count(&self) -> u32 {
        self.samples
    }
    pub fn status(&self) -> Status {
        self.frame.status
    }
    pub fn retained_gpu_bytes(&self) -> u64 {
        self.buffer_bytes() + self.street_bank.texture_bytes() + self.props_bank.texture_bytes() + crate::texture_resolution::rgba_texture_bytes(&self._texture)
    }
    fn buffer_bytes(&self) -> u64 {
        street::BUFFER+props::BUFFER+self.vertices.iter().chain(&self.paving).map(wgpu::Buffer::size).sum::<u64>()
            + self.poses.size()
            + self.options.size()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Frame>() + self.frame.bytes()
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "bin renderer/generation mismatch"
        );
        let s = r
            .source_scene
            .as_ref()
            .context("bin source scene removed")?;
        r.check_source_owner(s)?;
        ensure!(
            Arc::ptr_eq(&self.scene, s.city_token())
                && self.profile == s.profile()
                && self.samples == s.sample_count(),
            "bin scene/profile/samples mismatch"
        );
        let l = r
            .shared_lighting
            .as_ref()
            .context("bin source light removed")?;
        ensure!(
            Arc::ptr_eq(&self.lighting, l.atmosphere_resources().3),
            "bin shared lighting replaced"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        if self.frame.status.visible == 0 && !self.frame.status.has_fixed_furniture() {
            return;
        }
        let index = usize::from(!self.frame.status.street);
        self.draw_street(p,stats,index,false);
        self.draw_props(p, stats, false);
        p.set_pipeline(&self.pipelines[index]);
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        self.draw_paving(p,stats,index);
        if self.frame.status.visible == 0 {return;}
        p.set_vertex_buffer(0, self.vertices[index].slice(..));
        let count = if self.frame.status.street { 3576 } else { 108 };
        p.draw(0..count, 0..self.frame.status.visible as u32);
        stats.actor_draws += 1;
        stats.furniture_bin_draws += 1;
        stats.furniture_bin_instances += self.frame.status.visible as u64;
        stats.triangles += u64::from(count / 3) * self.frame.status.visible as u64;
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        if self.frame.status.visible == 0 && !self.frame.status.has_fixed_furniture() {
            return;
        }
        let index = usize::from(!self.frame.status.street);
        self.draw_street(p,stats,index,true);
        self.draw_props(p, stats, true);
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&self.pipelines[index]));
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        self.draw_paving(p,stats,index);
        if self.frame.status.visible == 0 {return;}
        p.set_vertex_buffer(0, self.vertices[index].slice(..));
        let count = if self.frame.status.street { 3576 } else { 108 };
        p.draw(0..count, 0..self.frame.status.visible as u32);
        stats.actor_draws += 1;
        stats.furniture_bin_draws += 1;
        stats.furniture_bin_instances += self.frame.status.visible as u64;
        stats.triangles += u64::from(count / 3) * self.frame.status.visible as u64;
    }
    pub(crate) fn clear(&mut self) {
        self.frame.clear();
    }
    pub(crate) fn retire(&mut self, ticket: Ticket) {
        if self.frame.pins.iter().any(|p| p.ticket == ticket) {
            self.clear();
        }
    }
}
impl Renderer {
    pub fn clear_furniture_bins(&mut self) {
        self.furniture_benches = None;
        self.furniture_bins = None;
    }
    pub fn clear_furniture_bin_draws(&mut self) {
        if let Some(b) = &mut self.furniture_bins {
            b.clear();
        }
    }
    pub fn install_furniture_bins(
        &mut self,
        s: &PreparedBins,
        a: &CanonicalBinAtlas,
        ready: ReadyBins,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s, a), "bin model/atlas source owner mismatch");
        self.furniture_bins = Some(ready);
        Ok(())
    }
    /// How cold the season is, 0 to 1: the planted beds die back.
    pub fn set_planting_season(&mut self, day: f64) {
        if let (Some(bank), Some(season)) = (&mut self.furniture_bins, sop_core::season::Season::at(day)) {
            bank.season = season.cold as f32;
        }
    }
    pub fn furniture_bins_ready(&self) -> bool {
        self.furniture_bins
            .as_ref()
            .is_some_and(|b| b.check(self).is_ok())
    }
    pub fn furniture_bins_owns(&self, source: &PreparedBins, atlas: &CanonicalBinAtlas) -> bool {
        self.furniture_bins.as_ref().is_some_and(|b| b.check(self).is_ok() && b.owns(source, atlas))
    }
    pub fn furniture_bin_status(&self) -> Status {
        self.furniture_bins
            .as_ref()
            .map_or_else(Status::default, ReadyBins::status)
    }
    pub fn retained_furniture_bin_gpu_bytes(&self) -> u64 {
        self.furniture_bins
            .as_ref()
            .map_or(0, ReadyBins::retained_gpu_bytes)
    }
    pub fn retained_furniture_bin_buffer_bytes(&self) -> u64 {
        self.furniture_bins
            .as_ref()
            .map_or(0, ReadyBins::buffer_bytes)
    }
    pub fn retained_furniture_bin_texture_bytes(&self) -> u64 {
        self.furniture_bins
            .as_ref()
            .map_or(0, |r|r.street_bank.texture_bytes()+r.props_bank.texture_bytes()+crate::texture_resolution::rgba_texture_bytes(&r._texture))
    }
    pub fn retained_furniture_bin_cpu_bytes(&self) -> usize {
        self.furniture_bins
            .as_ref()
            .map_or(0, ReadyBins::retained_cpu_bytes)
    }
    pub fn update_furniture_bins<'a>(
        &mut self,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        tiles: impl IntoIterator<Item = TileView<'a>>,
    ) -> Result<Status> {
        self.update_furniture_bins_with_rigid(camera, aspect, street, wear, tiles, &[], [0.,0.], street)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_furniture_bins_with_rigid<'a>(
        &mut self,
        camera: Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        tiles: impl IntoIterator<Item = TileView<'a>>,
        rigid: &[RigidPose<'_>],
        [seconds,dark]:[f64;2],
        pavement_detail: bool,
    ) -> Result<Status> {
        self.furniture_bins
            .as_ref()
            .context("bin kit unprepared")?
            .check(self)?;
        let bank = self.furniture_bins.as_mut().unwrap();
        let pages = &self.pages;
        // Litter comes and goes with the setting, even while the camera stands still.
        if bank.frame.litter != pavement_detail {
            bank.frame.camera = None;
        }
        let (camera, mut status, mut options) = bank.frame.prepare_with_rigid(
            camera,
            aspect,
            street,
            wear,
            bank.bounds[usize::from(!street)],
            tiles,
            |t| pages.get(&t).is_some_and(|p| p.ready),
            rigid,
        )?;
        self.device_loss.check_owner(&self.lighting_owner)?;
        ensure!(seconds.is_finite() && dark.is_finite(),"street furniture lighting and time");
        bank.frame.prepare_extras(&camera, [seconds, dark], pavement_detail, &mut status);
        options[2]=dark as f32;
        options[3]=bank.season;
        let clock_upload=if street && status.street_visible!=0{bank.street_bank.tick(&self.queue,((seconds/60.).floor().rem_euclid(720.)) as u32)}else{(0,0)};
        if !bank.frame.next.is_empty() {
            if let Some(benches) = &mut self.furniture_benches {
                benches.bin_prefix_written(bank.frame.next.len());
            }
            self.queue
                .write_buffer(&bank.poses, 0, bytemuck::cast_slice(&bank.frame.next));
        }
        if !bank.frame.paving.is_empty(){
            self.queue.write_buffer(&bank.poses,((MAX_INSTANCES+bank.frame.kept())*64) as u64,bytemuck::cast_slice(&bank.frame.paving));
        }
        let dirty = bank.frame.options != Some(options);
        if dirty {
            self.queue
                .write_buffer(&bank.options, 0, bytemuck::cast_slice(&options));
        }
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += clock_upload.0+((bank.frame.next.len()+bank.frame.paving.len()) * 64) as u64 + if dirty { 16 } else { 0 };
            u.1 += clock_upload.1+u64::from(!bank.frame.next.is_empty()) + u64::from(!bank.frame.paving.is_empty())+u64::from(dirty);
        }
        bank.frame.publish(camera, status, options);
        Ok(status)
    }
    pub(crate) fn check_furniture_bins_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(b) = &self.furniture_bins {
            b.check(self)?;
            if b.frame.status.visible > 0 || b.frame.status.has_fixed_furniture() {
                ensure!(
                    b.frame
                        .camera
                        .as_ref()
                        .is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(camera)),
                    "bin frame/camera mismatch"
                );
                for p in &b.frame.pins {
                    ensure!(
                        self.pages.get(&p.ticket).is_some_and(|p| p.ready),
                        "bin published tile retired"
                    );
                }
            }
        }
        Ok(())
    }
}
pub fn shader(profile: SourceProfile) -> String {
    let fog = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
        include_str!("../formed_sedan/atmosphere.wgsl").replace("formed_fog", "bins_fog")
    } else {
        "fn bins_fog(c:vec4<f32>,depth:f32)->vec4<f32>{return c;}".into()
    };
    let sun=if profile==SourceProfile::BaseLightingAtmosphereNoPost{crate::sun_shadows::WGSL}else{"fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{return 1.;}"};
    let lamps=if profile==SourceProfile::BaseLightingAtmosphereNoPost{crate::street_lamps::WGSL}else{"fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{return vec3(0.);}"};
    format!(
        "{sun}\n{lamps}\n{}\n{}\n{}\n{}\n{}\n{fog}",
        crate::eye_relative::WGSL,
        crate::material_closure::WGSL,
        crate::light_models::WGSL,
        include_str!("bins.wgsl"),
        include_str!("props.wgsl")
    )
}
