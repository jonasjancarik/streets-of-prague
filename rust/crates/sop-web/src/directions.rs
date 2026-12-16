//! Browser Source directions: the map pick (startmap.ts / native map), the
//! Satnav (satnav.ts), Shift lane assist taking its turns (assist.ts prefer),
//! the road ribbon and the automatic indicators (blinkers.ts). The rules are
//! the shared owners: sop_core::{satnav, indicators, lane_assist} through the
//! shared Native adapters `native_satnav`, `native_lane_assist`,
//! `native_navigation_line` and `native_minimap`, over the City's actual
//! accepted Roads. This module only binds them to the browser Source Cache,
//! its one-submission Queue window and the page. It moves no actor, owns no
//! router, route list, clock or save field.
//!
//! Funding (all from the same Source Cache, always before the storage exists):
//! - ribbon + indicator GPU: resident buffers and the recurring small writes
//!   of one Queue window, in the Source presentation GPU admission;
//! - their renderer headers: one CPU loan for the WebGame's life; the cold
//!   shader band only during preparation (initial and GPU recovery);
//! - a changed ribbon geometry: a transient GPU loan per upload, handed to that
//!   upload's own completion callback (never released at the call);
//! - the route line values: a dedicated Cache-prepaid graph budget, held while
//!   a destination exists;
//! - the open map's street picture: a CPU loan only while the map is open.
use crate::traffic::roads::Roads;
use anyhow::{Context, Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_core::{
    driving::{Car, VehicleKind},
    indicators::{self, Blinkers, Lamps, Side},
    network::{GraphBudget, GraphLimits},
    play::{Game, Ground},
    presentation::Transform,
    satnav::{Contact, Goal},
};
use sop_render::{navigation_indicators, navigation_route};
use sop_world::{
    MapIndex,
    geo::LocalProjection,
    streaming::{Cache, Coverage, NearbyTiles, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};

pub use sop_app::mvp::MapAction as Action;

/// Browser Queue window. Every browser frame begins only after the previous
/// frame's real `on_submitted_work_done` callback (`actor_frame_ready`), and
/// both recurring writes happen inside that open frame (`actor_frame_open`):
/// on WebGPU `writeBuffer` copies at the call, on GL2 wgpu-core's staging is
/// retired by the same completion that fires the callback. So at most one
/// image of each small write is outstanding. Native's three images come from a
/// blocking surface latency the browser does not have.
pub const QUEUE_IMAGES: u64 = 1;
/// Resident ribbon buffers plus the indicator uniform.
pub const GPU_RESIDENT: u64 = navigation_route::GPU_BYTES + navigation_indicators::UNIFORM_BYTES;
/// The ribbon progress and indicator uniform writes of the open window.
pub const GPU_QUEUE: u64 =
    QUEUE_IMAGES * (navigation_route::UNIFORM_BYTES + navigation_indicators::UNIFORM_BYTES);
/// Renderer headers of both prepared kits.
pub const RETAINED_CPU: usize =
    navigation_route::RETAINED_CPU_BYTES + navigation_indicators::RETAINED_CPU_BYTES;
/// Shader sources/modules while both kits are prepared.
pub const COLD_CPU: usize = navigation_route::COLD_CPU_BYTES + navigation_indicators::COLD_CPU_BYTES;
/// The open map's street picture (native_navigation_map's allowance).
const MAP_BYTES: usize = 4 * 1024 * 1024;

/// Actual body identity: Source Scene epoch and Original or full city ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Owner {
    pub epoch: u64,
    pub city: Option<u64>,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Input {
    on: Option<(Owner, Side)>,
    signal: Option<Side>,
    station: f64,
    speed: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Frame {
    input: Input,
    pose: bool,
    clock: f64,
    lamps: Option<Lamps>,
    published: bool,
    window: bool,
}
/// Source `car.spec.two === 'bike' || car.burnt`: motorbikes still indicate.
fn body_indicates(car: &Car) -> bool {
    car.burnt != Some(true)
        && !matches!(car.kind(), VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike))
}

#[derive(Default, serde::Serialize)]
struct Kit {
    /// Presentation GPU (resident + window) charged in the Source admission.
    funded: bool,
    /// Graphics generation whose renderer holds both prepared kits.
    prepared: Option<u64>,
    refusal: Option<&'static str>,
}
#[derive(Default, serde::Serialize)]
struct Uploads {
    geometry: u64,
    geometry_bytes: u64,
    deferred: u64,
    closed_window: u64,
}
struct LineBudget {
    budget: GraphBudget,
    _credit: TemporaryCpu,
}

pub struct Directions {
    pub satnav: crate::native_satnav::State,
    pub lane: crate::native_lane_assist::State,
    /// Before its budget: the line's lease drops before the prepaid credit.
    line: crate::native_navigation_line::State,
    line_budget: Option<LineBudget>,
    line_error: Option<&'static str>,
    ribbon_visible: bool,
    pub map: Map,
    blink: Blinkers<Owner>,
    frame: Option<Frame>,
    steps: u64,
    frames: u64,
    kit: Kit,
    uploads: Uploads,
    /// Renderer header loan; then this owner's own header (both last).
    kit_cpu: Option<TemporaryCpu>,
    _header: TemporaryCpu,
}

impl Directions {
    /// Header paid first; nothing else is allocated until it is needed.
    pub fn new(cache: &Cache<PreparedTile>) -> Result<Self> {
        let header = cache
            .reserve_temporary_cpu(size_of::<Self>())
            .context("Source directions header CPU")?;
        Ok(Self {
            satnav: Default::default(),
            lane: Default::default(),
            line: Default::default(),
            line_budget: None,
            line_error: None,
            ribbon_visible: false,
            map: Default::default(),
            blink: Default::default(),
            frame: None,
            steps: 0,
            frames: 0,
            kit: Kit::default(),
            uploads: Uploads::default(),
            kit_cpu: None,
            _header: header,
        })
    }
    /// Cold start: `headers` is the renderer-header loan, present only when
    /// the presentation GPU (resident + window) was also charged before any
    /// kit exists. None: nothing is prepared; the road ribbon is unavailable.
    pub fn fund(&mut self, headers: Option<TemporaryCpu>) {
        self.kit.funded = headers.is_some();
        if !self.kit.funded {
            self.kit.refusal = Some("memory");
        }
        self.kit_cpu = headers;
    }
    /// `memory` (funding refused) or `prepare` (the device refused the kits).
    pub fn refuse(&mut self, reason: &'static str) {
        self.kit.prepared = None;
        self.kit.refusal = Some(reason);
    }
    /// Whether the road ribbon (and so the indicators) can show on this renderer.
    pub fn ribbon_ready(&self, generation: u64) -> bool {
        self.kit.prepared == Some(generation)
    }
    pub fn cpu_bytes(&self) -> usize {
        self._header.bytes()
            + self.kit_cpu.as_ref().map_or(0, TemporaryCpu::bytes)
            + self.line_budget.as_ref().map_or(0, |b| b._credit.bytes())
            + self.map.cpu_bytes()
    }
    pub fn gpu_funded(&self) -> bool {
        self.kit.funded && self.kit_cpu.is_some()
    }
    /// Cold preparation on a renderer with its Source scene installed: the
    /// ribbon and indicator kits, checked against the paid invoice. The cold
    /// band is returned when this returns; a refusal installs no indicator
    /// (the ribbon's buffers stay paid by the presentation loan).
    pub async fn prepare_gpu(
        &mut self,
        cache: &Cache<PreparedTile>,
        renderer: &mut sop_render::Renderer,
        generation: u64,
    ) -> Result<()> {
        self.kit.prepared = None;
        ensure!(self.gpu_funded(), "directions kits are not funded");
        let _cold = cache
            .reserve_temporary_cpu(COLD_CPU)
            .context("Source directions cold shader band")?;
        renderer.prepare_navigation_route()?;
        let route = renderer.navigation_route_status().context("prepared route ribbon")?;
        ensure!(route.buffer_bytes <= navigation_route::GPU_BYTES, "route ribbon exceeds its paid invoice");
        renderer.prepare_navigation_indicators().await?;
        let s = renderer.navigation_indicators_status();
        ensure!(
            s.prepared
                && s.buffer_bytes <= navigation_indicators::UNIFORM_BYTES
                && s.retained_cpu_bytes + navigation_route::RETAINED_CPU_BYTES <= RETAINED_CPU,
            "indicator kit exceeds its paid invoice"
        );
        self.kit.prepared = Some(generation);
        self.kit.refusal = None;
        Ok(())
    }
    /// GPU recovery: the old kits died with their renderer; CPU phase stays.
    pub fn graphics_lost(&mut self) {
        self.kit.prepared = None;
        self.ribbon_visible = false;
    }
    /// A committed load/scene replacement. Same map keeps the picked place
    /// (shared `rebind`); plans, line, map, lane and phase never survive.
    pub fn reset_scene(&mut self, index: &Arc<MapIndex>) {
        self.satnav.rebind(index);
        self.lane.reset();
        self.map.reset();
        self.line.reset();
        self.line_budget = None;
        self.line_error = None;
        self.ribbon_visible = false;
        self.blink.reset();
        self.frame = None;
    }
    fn input(&self, game: &Game, owner: Option<Owner>) -> Input {
        let c = &game.car;
        let speed = c.speed();
        let station = self.satnav.station();
        // Only a driving line actually shown on the road can indicate.
        let signal = if self.ribbon_visible && self.line.geometry().is_some() {
            self.satnav.signal(speed)
        } else {
            None
        };
        let driven = game.driving && !game.boarding.active() && body_indicates(c);
        Input {
            on: signal.filter(|_| driven).zip(owner).map(|(side, o)| (o, side)),
            signal,
            station,
            speed,
        }
    }
    /// The completed fixed-step tail (never a held prefix/tail step): Satnav,
    /// then the blink phase with the same game dt.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f64,
        index: &Arc<MapIndex>,
        roads: &Roads,
        coverage: &Coverage,
        ground: &impl Ground,
        game: &Game,
        owner: Option<Owner>,
    ) {
        self.satnav.update(dt, index, roads, coverage, ground, game, None, Contact::None);
        let dt = if game.paused { 0. } else { dt };
        let input = self.input(game, owner);
        self.blink.step(dt, input.on);
        self.steps = self.steps.saturating_add(1);
    }
    /// Once a presented frame, after every body picture published. `pose` is
    /// the controlled body's authenticated drawn transform (or None).
    #[allow(clippy::too_many_arguments)]
    pub fn present(
        &mut self,
        renderer: &mut sop_render::Renderer,
        cache: &Cache<PreparedTile>,
        coverage: &Coverage,
        ground: &impl Ground,
        epoch: u64,
        terrain: u64,
        generation: u64,
        window: bool,
        game: &Game,
        owner: Option<Owner>,
        pose: Option<Transform>,
    ) {
        // Route values: prepaid while a destination exists, never otherwise.
        let bytes = crate::native_navigation_line::reservation(self.satnav.drawn());
        if self.line_budget.as_ref().is_some_and(|b| b._credit.bytes() < bytes) {
            self.line.reset();
            self.line_budget = None;
        }
        if self.satnav.target().is_none() {
            self.line.reset();
            self.line_budget = None;
            self.line_error = None;
        } else if self.satnav.drawn().is_some() && self.line_budget.is_none() {
            match cache.reserve_temporary_cpu(bytes) {
                Some(credit) => {
                    self.line_budget = Some(LineBudget {
                        budget: GraphBudget::new(GraphLimits { bytes, ..Default::default() }),
                        _credit: credit,
                    })
                }
                None => self.line_error = Some("route line memory is in use"),
            }
        }
        if let Some(b) = &self.line_budget {
            self.line_error = self
                .line
                .update(&b.budget, epoch, self.satnav.plan_serial(), terrain, self.satnav.drawn(), ground,
                    crate::native_navigation_line::Tiles {
                        at: &|p| coverage.at(p),
                        resident: &|id| cache.resident(id).is_some_and(|r| r.payload.is_some()),
                    })
                .err()
                .map(|_| "route line unavailable");
        }
        // Ribbon: only a prepared kit of THIS renderer, inside the open window.
        let prepared = self.kit.prepared == Some(generation) && renderer.navigation_route_status().is_some();
        if !window {
            self.uploads.closed_window = self.uploads.closed_window.saturating_add(1);
        }
        let mut geometry = self.line.geometry().filter(|_| prepared && window);
        let mut loan = None;
        let staged = navigation_route::staged_bytes(renderer.navigation_route_status(), geometry);
        if staged > navigation_route::UNIFORM_BYTES {
            let bytes = usize::try_from(staged - navigation_route::UNIFORM_BYTES).unwrap_or(usize::MAX);
            match cache.reserve_temporary_gpu(bytes) {
                Some(l) => {
                    self.uploads.geometry = self.uploads.geometry.saturating_add(1);
                    self.uploads.geometry_bytes = self.uploads.geometry_bytes.saturating_add(staged);
                    loan = Some(l);
                }
                None => {
                    self.uploads.deferred = self.uploads.deferred.saturating_add(1);
                    geometry = None;
                }
            }
        }
        let frame = geometry.map(|_| navigation_route::Frame {
            station: self.satnav.station(),
            arrow_offset: self.satnav.arrow_offset(),
            job: self.satnav.job(),
        });
        let result = if prepared {
            renderer.update_navigation_route(geometry, frame)
        } else {
            // Never let an unfunded renderer create its ribbon lazily.
            renderer.update_navigation_route(None, None)
        };
        if let Some(loan) = loan {
            // Flush, then hold the copy's credit until its real completion
            // (also after a refusal part-way through the writes).
            renderer.queue.submit([]);
            renderer.queue.on_submitted_work_done(move || drop(loan));
        }
        if result.is_err() {
            self.line_error = Some("route ribbon refused");
        }
        self.ribbon_visible = renderer.navigation_route_status().is_some_and(|s| s.visible);
        // Indicators: Source per-frame check over the actual drawn pose.
        let input = self.input(game, owner);
        let lamps = self.blink.frame(input.on, pose.is_some());
        let picture = match (lamps, pose) {
            (Some(l), Some(pose)) if l.lit && prepared && window => {
                let d = game.car.dimensions();
                let [front, back] = indicators::side_lamps(d.length, d.width, d.height, l.side);
                Some(navigation_indicators::Picture {
                    model: pose.render_matrix(),
                    lamps: [front.map(|v| v as f32), back.map(|v| v as f32)],
                })
            }
            _ => None,
        };
        let published = picture.is_some();
        if renderer.update_navigation_indicators(picture).is_err() {
            self.line_error = Some("indicator picture refused");
        }
        self.frames = self.frames.saturating_add(1);
        self.frame = Some(Frame { input, pose: pose.is_some(), clock: self.blink.clock(), lamps, published, window });
    }
    /// The minimap's route line from the same retained values (Source drawn()).
    pub fn minimap_route(&self, me: [f64; 2]) -> Option<sop_render::minimap::Route<'_>> {
        self.line.minimap(me, self.satnav.station(), self.satnav.job())
    }
    pub fn job(&self) -> bool {
        self.satnav.job()
    }
    pub fn status(&self, renderer: Option<&sop_render::Renderer>) -> serde_json::Value {
        serde_json::json!({
            "profile":"browser_source_directions",
            "satnav":self.satnav.status(),
            "lane_assist":self.lane.status(),
            "line":self.line.status(),"line_error":self.line_error,
            "line_budget":self.line_budget.as_ref().map(|b|serde_json::json!({"limit":b._credit.bytes(),"used":b.budget.usage().bytes})),
            "ribbon":{"visible":self.ribbon_visible,"render":renderer.and_then(|r|r.navigation_route_status())},
            "indicators":{"rate":indicators::RATE,"owner":self.blink.owner(),"clock":self.blink.clock(),"frame":self.frame,"steps":self.steps,"frames":self.frames,"render":renderer.map(|r|r.navigation_indicators_status())},
            "kit":self.kit,"uploads":self.uploads,
            "funding":{"queue_images":QUEUE_IMAGES,"gpu_resident":GPU_RESIDENT,"gpu_queue":GPU_QUEUE,"retained_cpu":self.kit_cpu.as_ref().map(TemporaryCpu::bytes),"cold_cpu":COLD_CPU,"header_cpu":self._header.bytes()},
            "map":self.map.status(),
        })
    }
}

/// Native `stream.joined()` stand-in for the route heights: changes whenever
/// the set of resident Source pages (ticket and generation) changes, so the
/// ribbon re-reads ready ground. Bounded by the resident cache; no allocation.
pub fn terrain_stamp(cache: &Cache<PreparedTile>) -> u64 {
    cache.residents().filter(|r| r.payload.is_some()).fold(0u64, |sum, r| {
        let t = r.ticket;
        let id = ((u64::from(t.tile.0 as u32) << 32) | u64::from(t.tile.1 as u32))
            ^ t.generation.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        sum.wrapping_add(id.wrapping_mul(0xbf58_476d_1ce4_e5b9) | 1)
    })
}

#[derive(serde::Deserialize)]
struct Outline {
    rings: Vec<Vec<f64>>,
}
impl Outline {
    fn contains(&self, [lon, lat]: [f64; 2]) -> bool {
        let mut odd = false;
        for r in &self.rings {
            let mut j = r.len() - 2;
            for i in (0..r.len()).step_by(2) {
                if (r[i + 1] > lat) != (r[j + 1] > lat)
                    && lon < r[i] + (r[j] - r[i]) * (lat - r[i + 1]) / (r[j + 1] - r[i + 1])
                {
                    odd = !odd;
                }
                j = i;
            }
        }
        odd
    }
}
/// The open map's owners; dropped (and its loan returned) when it closes.
struct Prepared {
    index: Arc<MapIndex>,
    projection: LocalProjection,
    city: Outline,
    roads: crate::native_minimap::State,
    nearby: NearbyTiles,
    _credit: TemporaryCpu,
}
impl Prepared {
    fn new(index: &Arc<MapIndex>, cache: &Cache<PreparedTile>) -> Result<Self> {
        let credit = cache.reserve_temporary_cpu(MAP_BYTES).context("map street picture CPU")?;
        let projection = LocalProjection::new(index.bbox_wgs84.context("map projection unavailable")?)?;
        let raw = include_bytes!("../../../../src/prague.json");
        ensure!(raw.len() <= 64 * 1024, "city outline encoded limit");
        let city: Outline = serde_json::from_slice(raw)?;
        let count: usize = city.rings.iter().map(Vec::len).sum();
        ensure!(
            city.rings.len() <= 32
                && count <= 8192
                && city.rings.iter().all(|r| r.len() >= 6 && r.len() % 2 == 0 && r.iter().all(|n| n.is_finite())),
            "city outline limit"
        );
        let p = Self {
            index: index.clone(),
            projection,
            city,
            roads: crate::native_minimap::State::new()?,
            nearby: NearbyTiles::new(4096)?,
            _credit: credit,
        };
        ensure!(p.retained_bytes() + 4096 <= MAP_BYTES, "map retained byte allowance");
        Ok(p)
    }
    fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.roads.retained_bytes()
            + self.nearby.retained_bytes()
            + self.city.rings.capacity() * size_of::<Vec<f64>>()
            + self.city.rings.iter().map(|r| r.capacity() * 8).sum::<usize>()
    }
}
/// Native map choice semantics (native_navigation_map) on a DOM map: the page
/// draws this street picture in CSS pixels; points are authentic map metres.
#[derive(Default)]
pub struct Map {
    prepared: Option<Prepared>,
    active: bool,
    centre: [f64; 2],
    half_height: f64,
    picture_centre: [f64; 2],
    selected: Option<Goal>,
    pending_point: Option<[f64; 2]>,
    /// A chosen search result's own name while its streets are still loading.
    pending_name: Option<Box<str>>,
    note: Option<&'static str>,
    revision: Option<u64>,
    dirty: bool,
    opens: u64,
    /// Find a place (F): kept across map closes (its query and the area's
    /// names), dropped with the Scene. Funded by its own Source Cache loans.
    search: Option<Box<crate::place_search::Search>>,
}
pub struct Outcome {
    pub goal: Option<Goal>,
    pub clear: bool,
    pub closed: bool,
}
impl Map {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn reset(&mut self) {
        let opens = self.opens;
        *self = Default::default();
        self.opens = opens;
    }
    pub fn open(&mut self, index: &Arc<MapIndex>, cache: &Cache<PreparedTile>, me: [f64; 2], current: Option<&Goal>) -> Result<()> {
        ensure!(!self.active, "map already open");
        ensure!(me.into_iter().all(f64::is_finite), "map actor point");
        if !self.prepared.as_ref().is_some_and(|p| Arc::ptr_eq(&p.index, index)) {
            self.prepared = None;
            self.prepared = Some(Prepared::new(index, cache)?);
        }
        self.centre = me;
        self.half_height = 560.;
        self.selected = current.cloned();
        self.pending_point = None;
        self.pending_name = None;
        self.active = true;
        self.revision = None;
        self.dirty = true;
        self.note = None;
        self.opens = self.opens.saturating_add(1);
        Ok(())
    }
    pub fn action(&mut self, action: Action) -> Result<Outcome> {
        ensure!(self.active, "map is closed");
        let mut out = Outcome { goal: None, clear: false, closed: false };
        // Native: while Find a place is up only closing reaches the map.
        if self.search_active() && !matches!(action, Action::Close) {
            return Ok(out);
        }
        match action {
            Action::Open => {}
            Action::Close => out.closed = true,
            Action::Confirm => {
                if self.selected.is_some() {
                    out.goal = self.selected.take();
                    out.closed = true;
                } else {
                    self.note = Some(if self.pending_point.is_some() { "loading" } else { "pick" });
                }
            }
            Action::Stop => {
                out.clear = true;
                out.closed = true;
            }
            Action::Left => self.centre[0] -= self.half_height * 0.2,
            Action::Right => self.centre[0] += self.half_height * 0.2,
            Action::Up => self.centre[1] += self.half_height * 0.2,
            Action::Down => self.centre[1] -= self.half_height * 0.2,
            Action::ZoomIn => self.half_height = (self.half_height / 1.5).max(80.),
            Action::ZoomOut => self.half_height = (self.half_height * 1.5).min(3000.),
        }
        let index = &self.prepared.as_ref().context("map owner absent")?.index;
        for k in 0..2 {
            self.centre[k] = self.centre[k].clamp(-index.origin[k], index.size[k] - index.origin[k]);
        }
        if out.closed {
            // The street picture's loan returns to the Source Cache now.
            self.active = false;
            self.prepared = None;
            self.pending_point = None;
            self.pending_name = None;
            if let Some(s) = self.search.as_deref_mut() {
                s.close();
            }
        } else {
            self.dirty = true;
        }
        Ok(out)
    }
    /// A tap/click in the page's map canvas, in its CSS pixels.
    pub fn pointer(&mut self, pixel: [f64; 2], extent: [f64; 2], roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<bool> {
        ensure!(self.active, "map is closed");
        ensure!(
            pixel.into_iter().chain(extent).all(f64::is_finite) && extent[0] >= 1. && extent[1] >= 1.,
            "map pointer"
        );
        if self.search_active() || pixel[0] < 0. || pixel[1] < 0. || pixel[0] > extent[0] || pixel[1] > extent[1] {
            return Ok(false);
        }
        let scale = self.half_height * 2. / extent[1];
        let point = [
            self.centre[0] + (pixel[0] - extent[0] / 2.) * scale,
            self.centre[1] - (pixel[1] - extent[1] / 2.) * scale,
        ];
        self.pick(point, roads, coverage, lang)
    }
    /// Keyboard/controller: the place under the middle of the map.
    pub fn pick_centre(&mut self, roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<bool> {
        ensure!(self.active, "map is closed");
        if self.search_active() {
            return Ok(false);
        }
        self.pick(self.centre, roads, coverage, lang)
    }
    pub fn selected(&self) -> Option<&Goal> {
        self.selected.as_ref()
    }
    /// A picked point whose streets are still loading.
    pub fn pending(&self) -> bool {
        self.pending_point.is_some()
    }
    fn pick(&mut self, point: [f64; 2], roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<bool> {
        let p = self.prepared.as_ref().context("map owner absent")?;
        let geo = p.projection.to_lon_lat(point[0], point[1])?;
        if !p.city.contains(geo) {
            self.note = Some("outside");
            return Ok(false);
        }
        // Inside Prague but past this map's indexed ground: said plainly,
        // never presented as a place the map covers.
        if coverage.at(point).is_none() {
            self.note = Some("beyond");
            return Ok(false);
        }
        self.pending_point = Some(point);
        self.pending_name = None;
        self.selected = None;
        let selected = self.resolve_pick(roads, coverage, lang)?;
        self.dirty = true;
        Ok(selected)
    }
    fn resolve_pick(&mut self, roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<bool> {
        let Some(point) = self.pending_point else { return Ok(false) };
        let p = self.prepared.as_mut().context("map owner absent")?;
        let (mut edges, mut work) = (0usize, 0usize);
        let mut best = 35.;
        let mut name = [0u8; 256];
        let mut len = 0;
        let known = roads.minimap_edges(coverage, point, 35., &mut p.nearby, |edge| {
            edges += 1;
            work += edge.raw().pts.len();
            ensure!(edges <= 16384 && work <= 131072, "map name query limit");
            if let Some(label) = edge.raw().name.as_deref().filter(|n| !n.is_empty()) {
                ensure!(label.len() <= 256, "map street-name length");
                for pair in edge.raw().pts.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let d2 = dx * dx + dy * dy;
                    let t = if d2 == 0. { 0. } else { ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / d2 }.clamp(0., 1.);
                    let d = (point[0] - a[0] - dx * t).hypot(point[1] - a[1] - dy * t);
                    if d < best {
                        best = d;
                        len = label.len();
                        name[..len].copy_from_slice(label.as_bytes());
                    }
                }
            }
            Ok(())
        })?;
        if known.missing_tiles != 0 || known.known_tiles == 0 {
            self.note = Some("loading");
            return Ok(false);
        }
        let label = if let Some(label) = self.pending_name.as_deref() {
            label
        } else if len == 0 {
            if lang == Lang::Cs { "Místo v Praze" } else { "A spot in Prague" }
        } else {
            std::str::from_utf8(&name[..len])?
        };
        self.selected = Some(Goal::new(point, label.to_owned())?);
        self.pending_point = None;
        self.pending_name = None;
        self.note = None;
        Ok(true)
    }
    pub fn search_active(&self) -> bool {
        self.search.as_deref().is_some_and(crate::place_search::Search::active)
    }
    /// F / "Find a place" on the open map. Its owner is funded first; a
    /// refusal leaves the map as it was and says so.
    pub fn search_open(&mut self, cache: &Cache<PreparedTile>) -> Result<bool> {
        ensure!(self.active, "map is closed");
        if self.search.is_none() {
            match crate::place_search::Search::new(cache) {
                Some(s) => self.search = Some(s),
                None => {
                    self.note = Some("search_busy");
                    return Ok(false);
                }
            }
        }
        if let Some(s) = self.search.as_deref_mut() {
            s.open();
        }
        Ok(true)
    }
    /// The search owner (open or closed: a closed one still discards a stale
    /// names read); callers check `active` before applying input.
    pub fn search_mut(&mut self) -> Option<&mut crate::place_search::Search> {
        self.search.as_deref_mut()
    }
    /// Native `search_pick`: the result goes through the same pick (Prague
    /// outline, this map's coverage, street readiness) and keeps its own name;
    /// the map centres on it and the search closes. A refused result keeps the
    /// search open with the reason. Nothing reaches the Satnav until Confirm.
    pub fn search_choose(&mut self, index: usize, roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<bool> {
        ensure!(self.active, "map is closed");
        let search = self.search.as_deref().filter(|s| s.active()).context("place search is closed")?;
        let (label, point, geographic) = search.hit(index)?;
        // The name on the stack (no heap), the point in map metres.
        let mut name = [0u8; 256];
        ensure!(label.len() <= name.len(), "place name length");
        let len = label.len();
        name[..len].copy_from_slice(label.as_bytes());
        let p = self.prepared.as_ref().context("map owner absent")?;
        // A place the projection cannot carry (another continent) is simply
        // outside Prague; it never becomes an error of the open map.
        let local = (if geographic { p.projection.to_local(point[0], point[1]).ok() } else { Some(point) })
            .filter(|l| l.iter().all(|v| v.is_finite() && v.abs() <= 1e7) && p.projection.to_lon_lat(l[0], l[1]).is_ok());
        let (origin, size) = (p.index.origin, p.index.size);
        let Some(point) = local else {
            self.note = Some("outside");
            if let Some(s) = self.search.as_deref_mut() {
                s.refused(index, "outside");
            }
            return Ok(false);
        };
        let accepted = self.pick(point, roads, coverage, lang)?;
        if let Some(note @ ("outside" | "beyond")) = self.note {
            if let Some(s) = self.search.as_deref_mut() {
                s.refused(index, note);
            }
            return Ok(false);
        }
        let label = std::str::from_utf8(&name[..len])?;
        if let Some(goal) = self.selected.take() {
            self.selected = Some(Goal::new(goal.point(), label.to_owned())?);
        } else {
            self.pending_name = Some(label.into());
        }
        self.centre = [point[0].clamp(-origin[0], size[0] - origin[0]), point[1].clamp(-origin[1], size[1] - origin[1])];
        if let Some(s) = self.search.as_deref_mut() {
            s.close();
        }
        self.dirty = true;
        Ok(accepted)
    }
    /// While open: finish a pick whose streets arrived, and rebuild the street
    /// picture after a pan/zoom or newly accepted roads (no clock or actor).
    pub fn update(&mut self, roads: &Roads, coverage: &Coverage, lang: Lang) -> Result<()> {
        if !self.active {
            return Ok(());
        }
        if self.pending_point.is_some() && self.revision != Some(roads.revision()) {
            self.resolve_pick(roads, coverage, lang)?;
        }
        let p = self.prepared.as_mut().context("map owner absent")?;
        if self.dirty || self.revision != Some(roads.revision()) {
            p.roads.reset_scene();
            let radius = (self.half_height * 1.5).min(5000.);
            let centre = self.centre;
            p.roads.update(
                1. / 12.,
                true,
                crate::native_minimap::Actor { x: centre[0], y: centre[1], h: 0. },
                roads.drive.count(),
                1.,
                |c, _, builder| roads.minimap_edges(coverage, c, radius, &mut p.nearby, |edge| builder.add(edge)),
            )?;
            self.picture_centre = centre;
            self.revision = Some(roads.revision());
            self.dirty = false;
        }
        Ok(())
    }
    /// The accepted street picture, relative to `picture_centre` (map metres),
    /// as one JS-owned copy. The page asks only when `revision` changed.
    pub fn segments(&self) -> Result<js_sys::Float32Array> {
        let layer = self.prepared.as_ref().and_then(|p| p.roads.layer());
        let segments = layer.map_or(&[][..], |l| l.segments);
        let out = js_sys::Float32Array::new_with_length(u32::try_from(segments.len() * 4)?);
        let mut buf = [0f32; 1024];
        for (c, chunk) in segments.chunks(256).enumerate() {
            for (i, s) in chunk.iter().enumerate() {
                buf[i * 4..i * 4 + 4].copy_from_slice(&[s.a[0], s.a[1], s.b[0], s.b[1]]);
            }
            let n = chunk.len() * 4;
            let start = u32::try_from(c * 1024)?;
            out.subarray(start, start + u32::try_from(n)?).copy_from(&buf[..n]);
        }
        Ok(out)
    }
    /// Source startmap.ts / native map wording for the page's dialog.
    pub fn view(&self, lang: Lang, walking: bool, me: [f64; 2], heading: f64, target: bool) -> serde_json::Value {
        let cs = lang == Lang::Cs;
        let t = |en: &'static str, c: &'static str| if cs { c } else { en };
        let layer = self.prepared.as_ref().and_then(|p| p.roads.layer());
        serde_json::json!({
            "open":self.active,
            "title":t("Map and directions","Mapa a navigace"),
            "question":if walking{t("Where do you want to walk?","Kam chceš dojít?")}else{t("Where do you want to drive?","Kam chceš jet?")},
            "hint":if walking{t("Click or tap where you want to walk.","Klikni nebo ťukni na místo, kam chceš dojít.")}else{t("Click or tap a street where you want to go.","Klikni nebo ťukni na ulici, kam chceš jet.")},
            "go":if walking{t("Walk here","Dojít sem")}else{t("Drive here","Jet sem")},
            "stop":target.then(||t("Stop navigating","Ukončit navigaci")),
            "close":t("Back","Zpět"),
            "zoom_in":t("Zoom in","Přiblížit"),"zoom_out":t("Zoom out","Oddálit"),
            "keys":t("Arrows move the map · +/− zoom · Enter choose · F find a place · K stop navigating · Esc back","Šipky posun mapy · +/− přiblížení · Enter vybrat · F najít místo · K ukončit navigaci · Esc zpět"),
            "find":t("Find a place","Najít místo"),
            "note":self.note.map(|n|match n{"loading"=>t("Loading streets…","Načítání ulic…"),"outside"=>t("Pick a spot inside Prague.","Vyber místo uvnitř Prahy."),"beyond"=>t("This map doesn’t reach that place yet.","Tahle mapa tam zatím nesahá."),"search_busy"=>t("Find a place can’t open right now; the map still works.","Hledání místa teď nejde otevřít; mapa funguje dál."),_=>t("Pick a place on the map first.","Nejdřív vyber místo na mapě.")}),
            "search":self.search.as_deref().filter(|s|s.active()).map(|s|s.view(lang)),
            "selected":self.selected.as_ref().map(|g|serde_json::json!({"name":g.name(),"point":g.point()})),
            "pending":self.pending_point,
            "centre":self.centre,"half_height":self.half_height,"me":me,"heading":heading,
            "picture":{"centre":self.picture_centre,"revision":layer.map(|l|l.revision),"ends":layer.map(|l|l.ends),"segments":layer.map_or(0,|l|l.segments.len())},
        })
    }
    pub fn cpu_bytes(&self) -> usize {
        self.prepared.as_ref().map_or(0, |p| p._credit.bytes())
            + self.search.as_deref().map_or(0, crate::place_search::Search::cpu_bytes)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"active":self.active,"opens":self.opens,"centre":self.centre,"half_height":self.half_height,"selected":self.selected,"pending_point":self.pending_point,"pending_name":self.pending_name,"note":self.note,"revision":self.revision,
            "roads":self.prepared.as_ref().map(|p|p.roads.status()),"reserved_bytes":if self.prepared.is_some(){MAP_BYTES}else{0},"retained_bytes":self.prepared.as_ref().map_or(0,Prepared::retained_bytes),
            "search":self.search.as_deref().map(crate::place_search::Search::status)})
    }
}
