//! Source cosmetic street family. One actual-picture slice; no fixed-step
//! work, gameplay RNG, collider, floor substitute or permanent World pin.
use crate::{App, assets::Assets, streaming::Streaming};
use anyhow::{Context, Result, ensure};
use sop_core::play::Ground as _;
use sop_render::street_vegetation as picture;
use sop_world::{
    bounded::World,
    streaming::{Cache, TemporaryCpu, TemporaryGpu, Ticket, TileId},
    street_vegetation::{self, grass, litter, roots},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone)]
struct Source {
    ticket: Ticket,
    world: Weak<World>,
    trees: u64,
    fallen: usize,
    signs: u64,
    shelters: Option<u64>,
    furniture: Option<u64>,
}
impl Source {
    fn same(&self, s: &Self) -> bool {
        self.ticket == s.ticket && self.world.ptr_eq(&s.world) && self.trees == s.trees
    }
}
struct Cell {
    key: grass::Cell,
    data: Option<grass::Prepared>,
    _cpu: Option<TemporaryCpu>,
    gpu: TemporaryGpu,
    uploaded: bool,
}
struct GrassJob {
    key: grass::Cell,
    builder: Option<grass::Builder>,
    data: Option<grass::Prepared>,
    cpu: TemporaryCpu,
}
struct Leaves {
    data: litter::Prepared,
    _cpu: TemporaryCpu,
    gpu: TemporaryGpu,
    uploaded: bool,
}
struct LeafJob {
    builder: Option<litter::Builder>,
    data: Option<litter::Prepared>,
    cpu: TemporaryCpu,
}
pub struct State {
    pub asset_credit: Arc<TemporaryCpu>,
    _metadata: TemporaryCpu,
    _kit: TemporaryGpu,
    cells: Vec<Cell>,
    grass: Option<GrassJob>,
    litter: Option<Leaves>,
    leaf_job: Option<LeafJob>,
    root_job:Option<(roots::Builder,TemporaryCpu)>,
    root_eye:[f64;2],
    sources: [Option<Source>; 49],
    owner: Weak<()>,
    eye: [f64; 2],
    litter_eye: [f64; 2],
    epoch: Option<u32>,
    shown: bool,
    leaves_on: bool,
    pub error: Option<String>,
    pub wait: Option<&'static str>,
    pub slices: u64,
    pub refused: u64,
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let asset_credit = Arc::new(
            cache
                .reserve_temporary_cpu(picture::assets::COLD_CPU_BYTES)
                .context("street vegetation cold CPU credit")?,
        );
        let metadata = cache
            .reserve_temporary_cpu(
                picture::CPU_METADATA_BYTES
                    + 49 * (size_of::<World>() + 2 * size_of::<usize>())
                    + size_of::<Self>()
                    + grass::CELLS * size_of::<Cell>(),
            )
            .context("street vegetation metadata CPU credit")?;
        let kit = cache
            .reserve_temporary_gpu(picture::KIT_GPU_BYTES)
            .context("street vegetation complete kit GPU credit")?;
        let mut cells = Vec::new();
        cells.try_reserve_exact(grass::CELLS)?;
        Ok(Self {
            asset_credit,
            _metadata: metadata,
            _kit: kit,
            cells,
            grass: None,
            litter: None,
            leaf_job: None,
            root_job:None,root_eye:[f64::INFINITY;2],
            sources: std::array::from_fn(|_| None),
            owner: Weak::new(),
            eye: [0.; 2],
            litter_eye: [f64::INFINITY; 2],
            epoch: None,
            shown: false,
            leaves_on: false,
            error: None,
            wait: None,
            slices: 0,
            refused: 0,
        })
    }
    pub fn shrink_asset(&mut self, source: &picture::assets::Prepared) -> Result<()> {
        if let Some(credit) = Arc::get_mut(&mut self.asset_credit) {
            credit.shrink_to(source.retained_bytes() + 128)?;
        }
        Ok(())
    }
    pub fn status(&self, renderer: Option<&sop_render::Renderer>) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"ready":self.error.is_none()&&renderer.is_some_and(|r|r.street_vegetation_ready()),"grass_cells":self.cells.len(),"grass_cards":self.cells.iter().filter_map(|c|c.data.as_ref()).map(|p|p.cards.len()).sum::<usize>(),"grass_pending":self.grass.is_some(),"litter_leaves":self.litter.as_ref().map_or(0,|p|p.data.leaves()),"litter_pending":self.leaf_job.is_some(),"recovering":self.shown&&(self.cells.iter().any(|c|!c.uploaded)||(self.leaves_on&&self.litter.as_ref().is_some_and(|p|!p.uploaded))),"cpu_bytes":self.asset_credit.bytes()+self._metadata.bytes()+self.cells.iter().filter_map(|c|c._cpu.as_ref()).map(TemporaryCpu::bytes).sum::<usize>()+self.grass.as_ref().map_or(0,|p|p.cpu.bytes())+self.litter.as_ref().map_or(0,|p|p._cpu.bytes())+self.leaf_job.as_ref().map_or(0,|p|p.cpu.bytes()),"gpu_credit":self._kit.bytes()+self.cells.iter().map(|c|c.gpu.bytes()).sum::<usize>()+self.litter.as_ref().map_or(0,|p|p.gpu.bytes()),"gpu_bytes":renderer.map_or(0,|r|r.street_vegetation_gpu_bytes()),"error":self.error,"wait":self.wait,"slices":self.slices,"refusals":self.refused,"grass_capacity":grass::CELLS,"litter_capacity":litter::LEAVES,"eye":self.eye,"receiver_only":true})
    }
    fn clear_roots(&mut self,renderer:&sop_render::Renderer){
        self.root_job=None;
        self.root_eye=[f64::INFINITY;2];
        renderer.stage_tree_roots(None);
    }
    fn advance_roots(&mut self,stream:&Streaming,renderer:&sop_render::Renderer,eye:[f64;2])->Result<()>{
        let distance=(eye[0]-self.root_eye[0]).hypot(eye[1]-self.root_eye[1]);
        if distance>=4.{
            self.root_job=None;
            if distance>15.{renderer.stage_tree_roots(None);}
            let count=near_trees(stream,eye,None);
            let bytes=roots::BYTES+roots::LIMIT*20*3*6*2+size_of::<roots::Builder>()+count*size_of::<litter::Tree>();
            let Some(credit)=stream.reserve_street_detail_cpu(bytes) else{
                self.wait=Some("root candidate CPU credit");
                self.refused+=1;
                return Ok(());
            };
            let mut list=Vec::new();
            list.try_reserve_exact(count)?;
            near_trees(stream,eye,Some(&mut list));
            self.root_job=Some((roots::Builder::new(list)?,credit));
            self.root_eye=eye;
        }
        if let Some((mut builder,credit))=self.root_job.take(){
            let mut ground=Environment { stream, roots: true };
            match source_slice(||builder.step(&mut ground),750){
                Ok(true)=>renderer.stage_tree_roots(Some((builder.finish()?,credit))),
                Ok(false)=>self.root_job=Some((builder,credit)),
                Err(e) if e.is::<street_vegetation::Pending>()=>{
                    self.root_job=Some((builder,credit));
                    self.wait=Some("root ground pending");
                }
                Err(e)=>return Err(e),
            }
        }
        Ok(())
    }
    fn advance(
        &mut self,
        stream: &Streaming,
        renderer: &mut sop_render::Renderer,
        eye: [f64; 2],
        on: bool,
        leaves: bool,
        host: (u32, &tokio::runtime::Runtime,bool),
    ) -> Result<()> {
        let (epoch, runtime,root_detail) = host;
        if !root_detail || !on || self.epoch!=Some(epoch){self.clear_roots(renderer);}
        if self.epoch != Some(epoch) {
            renderer.clear_street_vegetation();
            self.cells.clear();
            self.grass = None;
            self.litter = None;
            self.leaf_job = None;
            self.sources = std::array::from_fn(|_| None);
            self.litter_eye = [f64::INFINITY; 2];
            self.epoch = Some(epoch);
        }
        self.wait = None;
        self.eye = eye;
        self.shown = on;
        self.leaves_on = leaves;
        ensure!(
            eye.into_iter().all(f64::is_finite),
            "street vegetation actual camera"
        );
        let owner = renderer
            .street_vegetation_owner()
            .context("street vegetation current GPU owner")?;
        if !owner.ptr_eq(&self.owner) {
            self.clear_roots(renderer);
            self.owner = owner;
            self.error = None;
            renderer.clear_street_vegetation();
            for c in &mut self.cells {
                c.uploaded = false;
            }
            if let Some(p) = &mut self.litter {
                p.uploaded = false;
            }
        }
        if self.error.is_some() {
            self.grass = None;
            if self.leaf_job.take().is_some() {
                self.litter_eye = [f64::INFINITY; 2];
            }
            return Ok(());
        }
        if !on {
            self.grass = None;
            if self.leaf_job.take().is_some() {
                self.litter_eye = [f64::INFINITY; 2];
            }
            return Ok(());
        }
        self.slices = self.slices.saturating_add(1);
        let mut sources: [Option<Source>; 49] = std::array::from_fn(|_| None);
        let mut count = 0;
        for r in stream.cache.residents() {
            let Some(p) = r
                .payload
                .as_ref()
                .filter(|_| stream.cache.playable(r.ticket.tile))
            else {
                continue;
            };
            let b = p.world.bounds;
            let distance =
                (eye[0] - eye[0].clamp(b[0], b[2])).hypot(eye[1] - eye[1].clamp(b[1], b[3]));
            if distance > grass::FORGET + grass::CELL {
                continue;
            }
            ensure!(
                count < sources.len(),
                "street vegetation source witness bound"
            );
            sources[count] = Some(Source {
                ticket: r.ticket,
                world: Arc::downgrade(&p.world),
                trees: p.world.standing.as_ref().map_or(0, |s| s.occupancy_revision()),
                signs: p.world.traffic_sign_revision(),
                shelters: p.world.shelters.as_ref().map(|s| s.revision()),
                furniture: stream.benches.published_fixings(r.ticket),
                fallen: p.world.fence_sections.get().map_or(0, |s| s.count()),
            });
            count += 1;
        }
        // Cache residents are canonical TileId order. Exact tickets and Weak owners,
        // not an unordered resident hash or unrelated city publication counter.
        let changed = self
            .sources
            .iter()
            .zip(&sources)
            .any(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => !a.same(b),
                (None, None) => false,
                _ => true,
            });
        if changed {
            self.clear_roots(renderer);
            self.sources = sources;
            self.grass = None;
            self.leaf_job = None;
            self.litter_eye = [f64::INFINITY; 2];
            renderer.hide_street_litter();
            // Source revision invalidates empty findings and unpublished work.
            // Accepted nonempty cards own their sampled heights, just as Source
            // retains them until the40m forget distance; never pin a World.
            self.cells.retain(|c| c.data.is_some());
        } else {
            // A builder may span frames. Keep one live grid per unpublished
            // recipe. Published leaves and cards follow Source movement and
            // terrain invalidation, not each isolated falling prop.
            let mut cells_changed = false;
            let mut fence_changed = false;
            for (a, b) in self.sources.iter().zip(&sources) {
                if let (Some(a), Some(b)) = (a,b) {
                    cells_changed |= a.signs != b.signs || a.shelters != b.shelters
                        || a.furniture != b.furniture;
                    fence_changed |= a.fallen != b.fallen;
                }
            }
            if cells_changed || fence_changed {
                self.root_eye=[f64::INFINITY;2];
                self.grass = None;
                if cells_changed && self.leaf_job.take().is_some() {
                    self.litter_eye = [f64::INFINITY; 2];
                }
                self.sources = sources;
            }
        }
        self.cells.retain(|c| {
            if c.key.distance(eye) > grass::FORGET {
                renderer.retire_street_grass(c.key);
                false
            } else {
                true
            }
        });
        // streetLitter.street retargets a pending build too. Hide stale
        // leaves before any recovery upload or memory-pressure early return.
        let moved = (self.litter_eye[0] - eye[0]).hypot(self.litter_eye[1] - eye[1]);
        if !leaves || moved > 4. {
            if self.leaf_job.take().is_some() {
                self.litter_eye = [f64::INFINITY; 2];
            }
            if !leaves || moved > litter::REACH {
                renderer.hide_street_litter();
            }
        }
        // At most one <=4MiB geometry upload in an actual picture (including recovery).
        if leaves
            && let Some(p) = &mut self.litter
            && !p.uploaded
            && self.leaf_job.is_none()
            && !changed
            && (self.litter_eye[0] - eye[0]).hypot(self.litter_eye[1] - eye[1]) <= 4.
        {
            let Some(_queue) = stream.cache.reserve_temporary_gpu(p.data.vertex_bytes()) else {
                self.wait = Some("litter recovery Queue credit");
                return Ok(());
            };
            if let Err(e) = runtime.block_on(renderer.upload_street_litter(&p.data)) {
                self.error = Some(format!("{e:#}"));
                return Ok(());
            }
            p.uploaded = true;
            return Ok(());
        }
        for c in &mut self.cells {
            if !c.uploaded {
                if let Some(data) = &c.data {
                    let bytes = data.vertex_bytes() + data.index_bytes();
                    let Some(_queue) = stream.cache.reserve_temporary_gpu(bytes) else {
                        self.wait = Some("grass recovery Queue credit");
                        return Ok(());
                    };
                    if let Err(e) = runtime.block_on(renderer.upload_street_grass(data)) {
                        self.error = Some(format!("{e:#}"));
                        return Ok(());
                    }
                    c.uploaded = true;
                    return Ok(());
                }
                c.uploaded = true;
            }
        }
        if !stream.street_detail_admission_ready(0) {
            self.grass = None;
            if self.leaf_job.take().is_some() {
                self.litter_eye = [f64::INFINITY; 2];
            }
            self.wait = Some("required Source worker headroom");
            return Ok(());
        }
        if root_detail {self.advance_roots(stream,renderer,eye)?;}
        let mut ground = Environment { stream, roots: false };
        if leaves
            && (self.litter_eye[0] - eye[0]).hypot(self.litter_eye[1] - eye[1]) > 4.
            && self.leaf_job.is_none()
        {
            let trees = near_trees(stream, eye, None);
            let bytes = litter::RECIPE_BYTES
                + 2 * trees * size_of::<litter::Tree>()
                + size_of::<litter::Builder>();
            if let Some(cpu) = stream.reserve_street_detail_cpu(bytes) {
                let mut list = Vec::new();
                list.try_reserve_exact(trees)?;
                near_trees(stream, eye, Some(&mut list));
                let builder = litter::Builder::new(list, eye)?;
                ensure!(
                    builder.retained_bytes() <= cpu.bytes(),
                    "litter actual candidate CPU invoice"
                );
                self.leaf_job = Some(LeafJob {
                    builder: Some(builder),
                    data: None,
                    cpu,
                });
                self.litter_eye = eye;
            } else {
                self.wait = Some("litter candidate CPU credit");
                self.refused += 1;
            }
        }
        if leaves && self.leaf_job.is_none()
            && !changed
            && (self.litter_eye[0] - eye[0]).hypot(self.litter_eye[1] - eye[1]) <= 4.
            && self.litter.as_ref().is_some_and(|p| p.uploaded)
        {
            renderer.show_street_litter();
        }
        if let Some(mut pending) = self.leaf_job.take() {
            if pending.data.is_none() {
                match source_slice(
                    || pending.builder.as_mut().unwrap().step(&mut ground, 24),
                    750,
                ) {
                    Ok(true) => pending.data = Some(pending.builder.take().unwrap().finish()?),
                    Ok(false) => {}
                    Err(e) if e.is::<street_vegetation::Pending>() => {
                        self.wait = Some("litter actual indexed floor/context pending")
                    }
                    Err(e) => return Err(e),
                }
            }
            if let Some(data) = pending.data.as_ref() {
                let bytes = data.vertex_bytes();
                if let Some(mut candidate) = stream.cache.reserve_temporary_gpu(bytes * 2) {
                    let mut gpu = stream
                        .cache
                        .reserve_temporary_gpu(0)
                        .context("litter zero GPU owner")?;
                    pending.cpu.shrink_to(data.retained_bytes())?;
                    let transfer = gpu.prepare_transfer(&mut candidate, bytes)?;
                    let _upload = crate::native_cpu_phase("upload_litter");
                    if let Err(e) = runtime.block_on(renderer.upload_street_litter(data)) {
                        self.error = Some(format!("{e:#}"));
                        return Ok(());
                    }
                    transfer.publish();
                    let data = pending.data.take().unwrap();
                    self.litter = Some(Leaves {
                        data,
                        _cpu: pending.cpu,
                        gpu,
                        uploaded: true,
                    });
                    return Ok(());
                }
                self.wait = Some("litter current/candidate/Queue GPU credit");
            }
            self.leaf_job = Some(pending);
        }
        if self
            .grass
            .as_ref()
            .is_some_and(|g| g.key.distance(eye) > grass::REACH + grass::CELL)
        {
            self.grass = None;
        }
        if self.grass.is_none() {
            let c = grass::Cell::at(eye)?;
            let mut next = None;
            let mut nearest = f64::INFINITY;
            for i in -4..=4 {
                for j in -4..=4 {
                    let Some(i) = c.0.checked_add(i) else {
                        continue;
                    };
                    let Some(j) = c.1.checked_add(j) else {
                        continue;
                    };
                    let key = grass::Cell(i, j);
                    let distance = key.distance(eye);
                    if distance <= grass::REACH + grass::CELL * 0.7
                        && distance < nearest
                        && !self.cells.iter().any(|c| c.key == key)
                    {
                        nearest = distance;
                        next = Some(key);
                    }
                }
            }
            if let Some(key) = next {
                ensure!(
                    self.cells.len() < grass::CELLS,
                    "complete Source grass forget-circle capacity"
                );
                // Match a completed empty cell. The normal source revision
                // drops empty findings, and every cell has its own seed.
                let centre = key.centre();
                let half = grass::CELL * 0.5;
                // Coverage selects owners independently of rounded asset boxes.
                if stream.coverage.at(centre.map(|v| v - half)) == stream.coverage.at(centre.map(|v| v + half))
                    && let Ok(Some(tile)) = ground.tile(centre)
                    && let Ok(sound) = &tile.sound
                    && !sound.may_have_grass(centre, half)
                {
                    let _empty = crate::native_cpu_phase("empty_grass");
                    let gpu = stream.cache.reserve_temporary_gpu(0).context("empty grass owner")?;
                    self.cells.push(Cell { key, data: None, _cpu: None, gpu, uploaded: true });
                    return Ok(());
                }
                if let Some(cpu) = stream.reserve_street_detail_cpu(grass::Builder::bytes()) {
                    self.grass = Some(GrassJob {
                        key,
                        builder: Some(grass::Builder::new(key)?),
                        data: None,
                        cpu,
                    });
                } else {
                    self.wait = Some("grass candidate CPU credit");
                    self.refused += 1;
                }
            }
        }
        if let Some(mut pending) = self.grass.take() {
            if pending.data.is_none() {
                match source_slice(
                    || pending.builder.as_mut().unwrap().step(&mut ground, 24),
                    1000,
                ) {
                    Ok(true) => pending.data = Some(pending.builder.take().unwrap().finish()?),
                    Ok(false) => {}
                    Err(e) if e.is::<street_vegetation::Pending>() => {
                        self.wait = Some("grass actual indexed floor/context pending")
                    }
                    Err(e) => return Err(e),
                }
            }
            if let Some(data) = pending.data.as_ref() {
                let bytes = data.vertex_bytes() + data.index_bytes();
                if let Some(mut candidate) = stream.cache.reserve_temporary_gpu(bytes * 2) {
                    let mut gpu = stream
                        .cache
                        .reserve_temporary_gpu(0)
                        .context("grass zero GPU owner")?;
                    pending.cpu.shrink_to(data.retained_bytes())?;
                    let transfer = gpu.prepare_transfer(&mut candidate, bytes)?;
                    let _upload = crate::native_cpu_phase("upload_grass");
                    if let Err(e) = runtime.block_on(renderer.upload_street_grass(data)) {
                        self.error = Some(format!("{e:#}"));
                        return Ok(());
                    }
                    transfer.publish();
                    let data = pending.data.take().unwrap();
                    let empty = data.cards.is_empty();
                    let cpu = if empty { None } else { Some(pending.cpu) };
                    self.cells.push(Cell {
                        key: pending.key,
                        data: (!empty).then_some(data),
                        _cpu: cpu,
                        gpu,
                        uploaded: true,
                    });
                    return Ok(());
                }
                self.wait = Some("grass current/candidate/Queue GPU credit");
            }
            self.grass = Some(pending);
        }
        Ok(())
    }
}
fn source_slice(mut next: impl FnMut() -> Result<bool>, micros: u64) -> Result<bool> {
    let started = std::time::Instant::now();
    loop {
        if next()? {
            return Ok(true);
        }
        if started.elapsed() >= std::time::Duration::from_micros(micros) {
            return Ok(false);
        }
    }
}
fn near_trees(stream: &Streaming, eye: [f64; 2], mut out: Option<&mut Vec<litter::Tree>>) -> usize {
    let mut n = 0;
    for r in stream.cache.residents() {
        if !stream.cache.playable(r.ticket.tile) {
            continue;
        }
        let Some(t) = r.payload.as_ref().and_then(|p| p.world.standing.as_ref()) else {
            continue;
        };
        let all = t.instances.count() - t.instances.shrubs - t.instances.conifers;
        for i in 0..all {
            if let Some(tree) =
                litter::Tree::from_source(t.instances.matrices[i], t.instances.yearly[i], eye)
            {
                n += 1;
                if let Some(v) = &mut out {
                    v.push(tree);
                }
            }
        }
    }
    n
}
struct Environment<'a> {
    roots: bool,
    stream: &'a Streaming,
}
impl Environment<'_> {
    /// The tiles that a cell lies on; one can lie across a seam.
    fn tiles(&self, cell: grass::Cell, mut each: impl FnMut(&PreparedTile) -> Result<()>) -> Result<()> {
        let [x, y] = cell.centre();
        let h = grass::CELL / 2. - 1e-6;
        let mut seen = [None; 4];
        for (k, p) in [[x - h, y - h], [x + h, y - h], [x - h, y + h], [x + h, y + h]].into_iter().enumerate() {
            let Some(id) = self.stream.coverage.at(p) else { continue };
            if seen.contains(&Some(id)) {
                continue;
            }
            seen[k] = Some(id);
            if let Some(tile) = self.tile(p)? {
                each(tile)?;
            }
        }
        Ok(())
    }
    fn tile(&self, p: [f64; 2]) -> Result<Option<&PreparedTile>> {
        let Some(id) = self.stream.coverage.at(p) else {
            return Ok(None);
        };
        if !self.stream.cache.playable(id) || !self.stream.ready(p[0], p[1]) {
            return Err(street_vegetation::Pending("vegetation indexed Source pending").into());
        }
        let r = self
            .stream
            .cache
            .resident(id)
            .context("vegetation missing actual resident")?;
        let tile = r
            .payload
            .as_ref()
            .context("vegetation missing actual Source payload")?;
        ensure!(
            Arc::ptr_eq(&tile.world.index, self.stream.index()),
            "vegetation map owner"
        );
        Ok(Some(tile))
    }
}
impl street_vegetation::Ground for Environment<'_> {
    fn grass(&mut self, p: [f64; 2]) -> Result<bool> {
        let Some(t) = self.tile(p)? else {
            return Ok(false);
        };
        let sound = t
            .sound
            .as_ref()
            .map_err(|e| anyhow::anyhow!("vegetation actual Source footing: {e}"))?;
        if sound.foot_surface(p[0], p[1], 0, true)? != sop_world::sound_surface::Footing::Grass {
            return Ok(false);
        }
        // A tree in a cast-iron grate has neither grass nor bare roots over it; nor has a bed.
        if t.bins.as_ref().is_ok_and(|b|b.as_ref().is_some_and(|b|b.grate_at(p[0],p[1])||b.bed_at(p[0],p[1]))) {
            return Ok(false);
        }
        // Both Source grass queries reject all positive decks, including
        // railway spans that the lamp support search deliberately skips.
        if t.world.positive_deck_at(p[0], p[1])
            .ok_or(street_vegetation::Pending("vegetation bridge grids"))?
        {
            return Ok(false);
        }
        // Root collars start inside the tree's own occupied cell. Only
        // scattered grass checks solid cells and the standing fence index.
        if self.roots {
            return Ok(!t.world.water_at(p[0], p[1]).context("root water grid")?);
        }
        if self.stream.base_cell(p[0], p[1]) == 255 {
            return Ok(false);
        }
        let bounds = [[p[0] - 2.1, p[1] - 2.1], [p[0] + 2.1, p[1] + 2.1]];
        if !self.stream.source_crowd_region_ready(bounds) {
            return Err(street_vegetation::Pending(
                "grass actual neighbouring fence source pending",
            )
            .into());
        }
        // Authenticate the same local owners as the standing-section index.
        // Coverage bounds source_support to sixteen entries including seams.
        let mut owners = [TileId(0, 0); 16];
        let mut count = 0;
        for id in self.stream.coverage.source_support(bounds)? {
            if !self.stream.cache.playable(id) {
                continue;
            }
            let t = self
                .stream
                .cache
                .resident(id)
                .and_then(|r| r.payload.as_ref())
                .context("grass fence owner")?;
            let fences = t
                .mapped_fences
                .as_ref()
                .map_err(|e| anyhow::anyhow!("vegetation actual fence query: {e}"))?
                .as_deref()
                .context("vegetation fence preparation missing")?;
            fences.check(&t.world, t.source_digest)?;
            owners[count] = id;
            count += 1;
        }
        let blocked = self
            .stream
            .crowd_fence(p[0], p[1], 0.1, 0., &|i, j| {
                owners[..count].contains(&TileId(i, j))
            })
            .map_err(|e| anyhow::anyhow!("grass standing fence query: {e:?}"))?;
        Ok(!blocked)
    }
    fn wood(&mut self, p: [f64; 2]) -> Result<bool> {
        let Some(t) = self.tile(p)? else { return Ok(false) };
        let sound = t.sound.as_ref().map_err(|e| anyhow::anyhow!("vegetation actual Source footing: {e}"))?;
        Ok(sound.wood_at(p[0], p[1])?)
    }
    fn open(&mut self, p: [f64; 2]) -> Result<bool> {
        let Some(t) = self.tile(p)? else {
            return Ok(false);
        };
        Ok(self.stream.base_cell(p[0], p[1]) != 255
            && !t
                .world
                .water_at(p[0], p[1])
                .context("vegetation actual water grid")?)
    }
    fn height(&mut self, p: [f64; 2]) -> Result<Option<f64>> {
        if self.tile(p)?.is_none() {
            return Ok(None);
        }
        let h = self.stream.ground(p[0], p[1]);
        ensure!(h.is_finite(), "vegetation actual finite height");
        Ok(Some(h))
    }
    fn weeds(&mut self, cell: grass::Cell, out: &mut Vec<sop_world::ground_relief::weeds::Weed>) -> Result<()> {
        self.tiles(cell, |t| {
            let cues = t.ground_relief.as_ref().ok().and_then(|r| r.as_ref()?.cues.as_ref());
            for w in cues.into_iter().flat_map(|c| &c.weeds) {
                if grass::Cell::at(w.at.map(f64::from))? == cell {
                    out.try_reserve(1)?;
                    out.push(*w);
                }
            }
            Ok(())
        })
    }
    fn walls(&mut self, cell: grass::Cell, out: &mut Vec<grass::Wall>) -> Result<()> {
        self.tiles(cell, |t| {
            for row in t.world.tiles.iter().flat_map(|t| &t.metadata.walls) {
                let half = sop_world::steps::wall_half(row);
                for pair in row.pts.windows(2) {
                    let wall = grass::Wall { a: pair[0], b: pair[1], half };
                    if wall.distance(cell.centre()) < grass::CELL + half {
                        out.try_reserve(1)?;
                        out.push(wall);
                    }
                }
            }
            Ok(())
        })
    }
}
pub async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Arc<picture::assets::Prepared>>,
    location: &str,
    samples: u32,
    credit: &TemporaryCpu,
) -> Result<()> {
    ensure!(
        credit.bytes()
            >= source
                .as_ref()
                .map_or(picture::assets::COLD_CPU_BYTES, |s| s.retained_bytes()
                    + 128),
        "vegetation prepaid cold Source credit"
    );
    if source.is_none() {
        let assets = Assets::new(location)?;
        let raw = assets
            .read_bounded(picture::assets::FILE, picture::assets::ENCODED)
            .await?;
        *source = Some(
            tokio::task::spawn_blocking(move || {
                picture::assets::Prepared::decode(&raw).map(Arc::new)
            })
            .await??,
        );
    }
    renderer
        .prepare_street_vegetation(source.as_ref().unwrap(), samples)
        .await
}
impl App {
    // main.ts gates both streetGrass and litterGround on metro.view().
    // A lower road or a free camera over one still sees the surface outside.
    fn street_ground_detail(&self) -> bool {
        self.render_detail()
            && self.graphics_settings.ground().street_detail
            && self.metro_trip.trip.is_none()
    }
    pub(super) fn refresh_street_vegetation(&mut self) -> Result<()> {
        let on = self.street_ground_detail();
        let leaves = sop_core::season::Season::at(self.progress.season_day)
            .context("vegetation season")?
            .turn
            > 0.4;
        let photo_focus = self.vegetation_focus();
        let (Some(camera), Some(gpu), Some(stream)) =
            (self.camera, self.gpu.as_mut(), self.streaming.as_mut())
        else {
            return Ok(());
        };
        if !gpu.renderer.street_vegetation_ready() {
            return Ok(());
        }
        let Some(mut state) = stream.street_vegetation.take() else {
            return Ok(());
        };
        let result = (|| -> Result<()> {
            if let Some(source) = self.street_vegetation_source.as_ref() {
                state.shrink_asset(source)?;
            }
            state.advance(
                stream,
                &mut gpu.renderer,
                photo_focus.unwrap_or([camera.eye[0], -camera.eye[2]]),
                on,
                leaves,
                (self.scene_epoch, &self.runtime,self.graphics_settings.inputs().street.tree_wood==1.),
            )
        })();
        if let Err(e) = &result {
            state.error = Some(format!("{e:#}"));
        }
        stream.street_vegetation = Some(state);
        result
    }
    pub(super) fn street_vegetation_packet(
        &self,
        packet: sop_render::source_scene::SourceFramePacket,
    ) -> Result<sop_render::source_scene::SourceFramePacket> {
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.street_vegetation_ready())
        {
            return Ok(packet);
        }
        let on = self.street_ground_detail();
        let mut input = picture::Input::with_straw(
            self.progress.season_day,
            self.progress.weather.conditions(),
            self.weather.borrow().time,
            on,
            on,
            self.options.straw,
        )?;
        input.photo_focus = self.vegetation_focus();
        Ok(packet.with_street_vegetation(input))
    }
    pub(super) fn street_vegetation_status(&self) -> serde_json::Value {
        self.streaming
            .as_ref()
            .and_then(|s| s.street_vegetation.as_ref())
            .map_or(serde_json::Value::Null, |s| {
                s.status(self.gpu.as_ref().map(|g| &g.renderer))
            })
    }
    pub(super) fn street_detail_available(&self) -> bool {
        self.material_edit_available()
            && self
                .streaming
                .as_ref()
                .is_some_and(|s| s.street_vegetation.is_some())
            && self.gpu.as_ref().is_some_and(|g| {
                g.renderer.street_vegetation_ready() && g.renderer.mapped_fences_ready()
            })
    }
}
