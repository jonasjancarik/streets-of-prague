//! Bounded Source close-interest jobs and publication. Source clock/RNG unchanged.
use crate::{Event, native_physics_main, profiling::TrackedAssets};
use anyhow::{Context as _, Result, ensure};
use sop_render::{Renderer, close_facades::Group};
use sop_world::AssetSource;
use sop_world::{
    bounded::World,
    building_close::{self, Complete, Flight, Key, Source},
    facade_route::FacadeChunk,
    streaming::{Cache, TemporaryCpu, Ticket},
    tile_job::PreparedTile,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
const WALLS: usize = building_close::MAX_SOURCE_WALLS;
use sop_app::persistence::graphics::{CloseFacades,Street};
mod selection;
use selection::Interest;
mod admission;
mod plates;
mod boards;
mod displays;
mod outcome;
use outcome::Outcome;
const FLIGHTS: usize = admission::FLIGHTS;
const JOB_BYTES: usize = building_close::PREPARATION_BYTES;
const fn historical_metadata_bytes(walls:usize)->usize{ 2 * walls * std::mem::size_of::<usize>()
    // Current and in-flight weak selection-token envelopes; keys never pin
    // complete geometry outside the actual resident cache owner.
    + 2 * (std::mem::size_of::<Vec<Key>>() + 2 * std::mem::size_of::<usize>()
        + walls * std::mem::size_of::<Key>())
    + sop_world::streaming::NATIVE_CPU_WORLDS * std::mem::size_of::<Weak<Vec<Key>>>()
    + 1024 // bounded Source/kept/planned Arc and borrowed draw-list envelopes
    + boards::CAPACITY*(std::mem::size_of::<boards::Kept>()
        + 2*std::mem::size_of::<sop_render::frontage_boards::Draw<'static>>()
        + 16*std::mem::size_of::<Arc<building_close::Board>>())
    + sop_render::frontage_boards::METADATA_BYTES // retained/prepared actor-buffer metadata
    + 128 * 1024
    + building_close::captions::BOROUGH_BYTES
    + walls
        * 4
        * (std::mem::size_of::<StreetSummary>()
            + 320
            + std::mem::size_of::<String>()
            + 256
            + std::mem::size_of::<&str>())
    + walls * std::mem::size_of::<Vec<StreetSummary>>()}
// Preserve the complete historical24-wall invoice; pay every additional
// Source Max selection/candidate row/Arc/draw envelope before allocation.
const METADATA_BYTES:usize=building_close::signs::POOL_BYTES+plates::BYTES+40*std::mem::size_of::<Group<'static>>()+historical_metadata_bytes(WALLS)+(WALLS-24)*(
    std::mem::size_of::<Row>()+2*std::mem::size_of::<Interest>()
    +6*std::mem::size_of::<Arc<Complete>>()+std::mem::size_of::<Group<'static>>()
    +4*std::mem::size_of::<usize>())
    +2*std::mem::size_of::<Option<CloseFacades>>()+std::mem::size_of::<Option<Street>>()
    +std::mem::size_of::<Option<(Ticket, usize)>>()
    +24*std::mem::size_of::<Attempt>()
    // Retained and candidate draw owners, page groups, and simultaneous
    // selected, supported, reserved, replacement and rollback references.
    +(FLIGHTS-16)*(2*std::mem::size_of::<Kept>()+2*std::mem::size_of::<Group<'static>>()
        +16*std::mem::size_of::<Arc<Flight>>());
const _:()=assert!(METADATA_BYTES<JOB_BYTES);
/// Prefer a full geometry phase plus both immutable inputs. Under
/// pressure, keep the original all-inclusive phase available when the
/// inputs fit. Both quotes include dynamic country scratch exactly once.
fn worker_prices(world: usize, source: usize, country: usize) -> Result<[Option<usize>; 2]> {
    let pins = world.checked_add(source).context("close input pin overflow")?;
    let basic = JOB_BYTES.checked_add(country).context("close country phase overflow")?;
    let full = basic.checked_add(pins).context("close worker quote overflow")?;
    let ceiling = sop_world::tile_job::physics_budget::WORKER_BYTES;
    // Even the lightest facade holds both inputs while it reserves
    // the label decoder. If that alone fills the small job, wait for
    // full credit instead of submitting a worker that cannot finish.
    let room = JOB_BYTES.saturating_sub(building_close::labels::INPUT_PHASE_BYTES);
    Ok([(full <= ceiling).then_some(full),
        (pins != 0 && pins < room && basic <= ceiling).then_some(basic)])
}
struct Capped<'a>(
    &'a TrackedAssets,
    &'a AtomicBool,
    Option<crate::assets::dynamic_country::Scoped<'a>>,
);
impl AssetSource for Capped<'_> {
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.read(path).await {
            Ok(v) => Ok(Some(v)),
            Err(error)
                if error.chain().any(|cause| {
                    cause
                        .downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                        || cause
                            .downcast_ref::<reqwest::Error>()
                            .is_some_and(|e| e.status() == Some(reqwest::StatusCode::NOT_FOUND))
                }) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        ensure!(!self.1.load(Ordering::Acquire), "close IO cancelled");
        let limit = if path == "addresses.json" {
            64 * 1024
        } else if path == "districts.json" {
            1024 * 1024
        } else if path.starts_with("tiles/") {
            building_close::labels::TILE_INPUT_BYTES
        } else {
            512 * 1024
        };
        let bytes = match &self.2 {
            Some(scope) => scope.read_bounded(path, limit).await?,
            None => self.0.inner.read_bounded(path, limit).await?,
        };
        ensure!(!self.1.load(Ordering::Acquire), "close IO cancelled");
        Ok(bytes)
    }
}
// streetFacades.ts retries a failed wall after five real seconds without
// requiring another camera move. Neither an in-flight nor a published wall
// may be scheduled twice. The row owns no worker credit while waiting.
#[derive(Clone, Copy)]
enum Attempt {
    Ready,
    Started,
    Retry(Instant),
}
impl Attempt {
    fn due(self, now: Instant) -> bool {
        match self {
            Self::Ready => true,
            Self::Started => false,
            Self::Retry(failed) => now.saturating_duration_since(failed) >= Duration::from_secs(5),
        }
    }
}

struct Row {
    source_none: bool,
    summary: Option<Box<Summary>>,
    key: Key,
    source: Weak<Source>,
    world: Weak<World>,
    wanted: bool,
    attempt: Attempt,
    visible: bool,
    plate_mask: u8,
    // Source's stable sort retains the earlier offer on an exact tie.
    // Device recovery keeps its order, actual removal ends the offer.
    plate_order: Option<u64>,
    error: Option<String>,
    cpu: usize,
}
#[derive(serde::Serialize)]
struct Summary {
    style: usize,
    look: usize,
    streets: Vec<StreetSummary>,
    target: [f32; 3],
    triangles: [usize; 17],
    peak_bytes: usize,
    input_pin_bytes: usize,
    retained_bytes: usize,
    work: usize,
    real_houses: usize,
    real_streets: usize,
    labels: Vec<[String; 2]>,
}
#[derive(serde::Serialize)]
struct StreetSummary {
    name: String,
    caption: String,
    target: [f32; 3],
}
impl Summary {
    fn new(c: &Complete) -> Self {
        let wall = c
            .primary
            .source
            .walls
            .iter()
            .find(|w| w.id == c.primary.key.wall)
            .unwrap();
        let word = wall.shops.iter().find(|s| s[2] >= 0.).map(|s| s[2]);
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        let input = c.primary.facade.complete();
        for (i, a) in input.details().iter().enumerate() {
            if a[2] == 13. && word.is_none_or(|w| a[3].floor() == w) {
                for k in 0..3 {
                    bounds[0][k] = bounds[0][k].min(input.positions()[i][k]);
                    bounds[1][k] = bounds[1][k].max(input.positions()[i][k]);
                }
            }
        }
        if !bounds[0][0].is_finite() {
            bounds = wall.bounds;
        }
        Self {
            style: wall.input[0].facade[3].floor() as usize,
            look: (((f64::from(wall.input[0].facade[3])
                - f64::from(wall.input[0].facade[3]).floor())
                * 32768.)
                .floor() as usize)
                % 16,
            streets: c
                .labels
                .streets
                .iter()
                .map(|s| StreetSummary {
                    name: s.name.clone(),
                    caption: s.caption.clone().unwrap_or_default(),
                    target: c.primary.facade.complete().plate_mounts()[s.mount],
                })
                .collect(),
            target: std::array::from_fn(|k| (bounds[0][k] + bounds[1][k]) * 0.5),
            triangles: *c.primary.facade.triangle_counts(),
            peak_bytes: c.peak_bytes,
            input_pin_bytes: c.input_pin_bytes,
            retained_bytes: c.retained_bytes,
            work: c.work,
            real_houses: c.labels.houses.len(),
            real_streets: c.labels.streets.len(),
            labels: c
                .labels
                .houses
                .iter()
                .take(4)
                .map(|h| [h.cp.clone(), h.co.clone()])
                .collect(),
        }
    }
}
impl Row {
    fn current(&self, cache: &Cache<PreparedTile>) -> bool {
        cache
            .resident(self.key.ticket.tile)
            .filter(|r| r.ticket == self.key.ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| {
                self.world.ptr_eq(&Arc::downgrade(&p.world))
                    && p.shell
                        .as_ref()
                        .ok()
                        .and_then(Option::as_ref)
                        .and_then(|s| s.close.as_ref().ok())
                        .is_some_and(|s| self.source.ptr_eq(&Arc::downgrade(s)))
            })
    }
}
struct Pending {
    key: Key,
    cancel: Arc<AtomicBool>,
}
struct Kept {
    flight: Arc<Flight>,
    draw: FacadeChunk,
    _charge: TemporaryCpu,
}
pub struct Finished {
    scope: Weak<()>,
    key: Key,
    result: Result<Outcome, String>,
    _permit: Arc<TemporaryCpu>,
}
/// Apply the distance trial only to this consumer of the street tier.
/// The overhead model radius and the rest of the quality row stay untouched.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Request {
    street: Street,
    extend_authored: bool,
}

impl Request {
    pub(super) fn for_view(street: Street, street_view: bool) -> Self {
        static MODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let mode = MODE.get_or_init(|| std::env::var("SOP_FRONT_RANGE").unwrap_or_else(|_| {
            if sop_render::graphics_mode::enhanced() { "max".into() } else { String::new() }
        }));
        Self::new(street, street_view, mode)
    }

    fn new(street: Street, street_view: bool, mode: &str) -> Self {
        if street_view && matches!(mode, "tier" | "max") && street.wall_reach > 42. {
            let street = if mode == "max" && Some(street) == Street::from_source("ultra") {
                Street::from_source("max").expect("built-in maximum")
            } else {
                street
            };
            Self { street, extend_authored: true }
        } else {
            Self { street, extend_authored: false }
        }
    }
}

#[test]
fn front_range_changes_only_detailed_street_views() {
    let tier = |key| Street::from_source(key).unwrap();
    let ultra = tier("ultra");
    assert_eq!(Request::new(ultra, true, "max").street, tier("max"));
    let same = Request::new(ultra, true, "tier");
    assert!(same.extend_authored);
    assert_eq!(same.street, ultra);
    assert!(!Request::new(ultra, true, "").extend_authored);
    assert!(!Request::new(tier("high"), true, "max").extend_authored);
    for overhead in [ultra, ultra.overhead(90.), tier("low").overhead(90.)] {
        let request = Request::new(overhead, false, "max");
        assert!(!request.extend_authored);
        assert_eq!(request.street, overhead);
    }
}

#[derive(Default)]
pub struct State {
    signs: building_close::signs::Pool,
    rows: Vec<Row>,
    pending: Vec<Pending>,
    kept: Vec<Kept>,
    grid_revision: u64,
    boards:Vec<boards::Kept>,
    board_upload_bytes:u64,
    last_eye: Option<[f64; 3]>,
    revision: u64,
    serial: u64,
    epoch: u64,
    active: bool,
    street:Option<Request>,
    requested:Option<CloseFacades>,
    quality:Option<CloseFacades>,
    scene_flights: usize,
    interest_total: usize,
    scope: Arc<()>,
    dirty: Vec<Ticket>,
    backpressure: Option<&'static str>,
    pub(crate) gpu_wait: Option<(Ticket, usize)>,
    live_plates: Vec<(Ticket, String)>,
    admission_deferred: usize,
    pub(crate) shade_waiting: Option<Ticket>,
    // All actual metadata buffers above drop before their retained Cache loan.
    metadata: Option<TemporaryCpu>,
}
fn same(a: &Flight, b: &Flight) -> bool {
    admission::same(a, b)
}
fn bounded(error: impl std::fmt::Display) -> String {
    let mut s = format!("{error}");
    if s.len() > 1024 {
        let mut n = 1024;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s.truncate(n);
    }
    s
}
impl State {
    pub fn pending_jobs(&self) -> usize {
        self.pending.len()
    }
    pub(super) fn grid_revision(&self) -> u64 { self.grid_revision }
    pub fn overlay_cell(&self, raw: u8, x: f64, y: f64, level: i32) -> u8 {
        if raw == 0 && level == 0 && self.kept.iter().any(|k| k.flight.contains(x, y)) {
            255
        } else {
            raw
        }
    }
    pub fn cancel_all(&mut self) {
        for p in &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
    pub fn reset_render(&mut self) {
        self.gpu_wait = None;
        self.live_plates.clear();
        for r in &mut self.rows {
            r.visible = false;
            r.plate_mask = 0;
        }
    }
    pub fn finish(
        &mut self,
        mut finished: Finished,
        cache: &mut Cache<PreparedTile>,
        renderer: Option<&mut Renderer>,
        shades: &mut crate::native_foot_shade::State,
    ) -> Result<bool> {
        if !finished.scope.ptr_eq(&Arc::downgrade(&self.scope)) {
            return Ok(false);
        }
        let Some(i) = self.pending.iter().position(|p| p.key == finished.key) else {
            return Ok(false);
        };
        let pending = self.pending.remove(i);
        if pending.cancel.load(Ordering::Acquire) {
            if let Some(row) = self.rows.iter_mut().find(|r| r.key == finished.key && r.current(cache)) {
                row.attempt = Attempt::Ready;
            }
            return Ok(false);
        }
        let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r.key == finished.key && r.current(cache))
        else {
            return Ok(false);
        };
        let result = std::mem::replace(&mut finished.result, Err("consumed".into()));
        let complete = match result {
            Ok(Outcome::Modeled(c)) => c,
            Ok(Outcome::SourceNone(none)) => {
                ensure!(none.matches(&row.source,&row.key),"close Source None owner changed");
                ensure!(row.cpu==0&&!row.visible&&row.summary.is_none(),"Source None cannot replace an admitted close wall");
                if !row.wanted{return Ok(false);}
                let source=row.source.upgrade().context("close empty current Source disappeared")?;
                let p=cache.resident(row.key.ticket.tile).and_then(|r|r.payload.as_ref()).context("close empty current page")?;
                if outcome::publish_empty(&none,&source,&row.key,&p.world.index,row.wanted,&||pending.cancel.load(Ordering::Acquire),&mut self.last_eye)?{row.source_none=true;row.error=None;}
                return Ok(false);
            }
            Err(e) => {
                row.attempt = Attempt::Retry(Instant::now());
                row.error = Some(e);
                return Ok(false);
            }
        };
        let p = cache
            .resident(row.key.ticket.tile)
            .unwrap()
            .payload
            .as_ref()
            .unwrap();
        if !row.source.ptr_eq(&Arc::downgrade(&complete.primary.source))
            || complete.flights.iter().any(|f| !f.owns_world(&p.world))
        {
            return Ok(false);
        }
        let source = p
            .shell
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .close
            .as_ref()
            .unwrap()
            .clone();
        let mut next = p.close.iter().cloned().collect::<Vec<_>>();
        ensure!(next.len() < WALLS, "close optional bank full");
        let cpu = complete.retained_bytes + 2 * std::mem::size_of::<usize>() + 64;
        let summary = Box::new(Summary::new(&complete));
        ensure!(cpu <= JOB_BYTES, "close retained optional job bound");
        // The inner builder has joined and dropped its guard. The optional
        // lane retains only a Weak slot token; a real remaining strong owner
        // must never be treated as exclusive publication credit.
        let mut permit=match Arc::try_unwrap(finished._permit){
            Ok(permit)=>permit,
            Err(permit)=>{
                drop(complete);
                drop(permit);
                anyhow::bail!("close completed worker credit still shared");
            }
        };
        if !cache.add_fine_cpu_from_permit(row.key.ticket, cpu,&mut permit) {
            row.attempt = Attempt::Retry(Instant::now());
            row.error = Some("shared CPU budget".into());
            // This unpublished output still belongs to the actual worker.
            drop(complete);
            return Ok(false);
        }
        next.push(Arc::new(complete));
        match cache.replace_close_bank(row.key.ticket, &source, Arc::new(next)) {
            Ok(old) => drop(old),
            Err(e) => {
                // replace_close_bank owns and drops the entire rejected next
                // Arc/Vec BEFORE returning Err. Only now refund its resident
                // charge; no candidate output can escape uncharged.
                ensure!(
                    cache.release_fine_cpu_bytes(row.key.ticket, cpu),
                    "close failed CPU reservation release"
                );
                return Err(e);
            }
        }
        row.summary = Some(summary);
        row.error = None;
        row.cpu = cpu;
        shades.reconcile(cache, renderer)?;
        Ok(true)
    }
    /// Canonical Source tier interest, keep+8m, refresh on3m motion or real
    /// source residency change. Failed workers retry independently of selection.
    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        epoch: u64,
        revision: u64,
        eye: [f64; 3],
        street:Request,
        active: bool,
        walker: Option<[f64; 2]>,
        cache: &mut Cache<PreparedTile>,
        shades: &mut crate::native_foot_shade::State,
        physics: &mut native_physics_main::State,
        renderer: &mut Renderer,
        assets: Arc<TrackedAssets>,
        runtime: &tokio::runtime::Runtime,
        proxy: &winit::event_loop::EventLoopProxy<Event>,
        other_jobs: usize,
        mut reserve_job: impl FnMut(&Cache<PreparedTile>, usize) -> Option<Arc<TemporaryCpu>>,
    ) -> Result<()> {
        self.backpressure = None;
        self.gpu_wait = None;
        self.admission_deferred = 0;
        self.shade_waiting = None;
        self.dirty
            .retain(|t| cache.resident(t.tile).is_some_and(|r| r.ticket == *t));
        self.live_plates.retain(|(t,_)| cache.resident(t.tile).is_some_and(|r| r.ticket == *t));
        self.scene_flights = physics.step_keys().count();
        ensure!(
            self.scene_flights <= FLIGHTS,
            "actual Scene flight bank bound"
        );
        if physics.requested() && self.epoch == epoch {
            ensure!(
                self.kept
                    .iter()
                    .all(|k| physics.step_keys().any(|(t, w, o, d)| t.tile
                        == k.flight.key().ticket.tile
                        && w == k.flight.key().wall
                        && o == k.flight.ordinal()
                        && d == k.flight.key().digest)),
                "authoritative Scene/close step ownership lost"
            );
        }
        let quality=if self.street==Some(street){self.quality.expect("accepted close input")}
            else {let Some(q)=street.street.close_facades().filter(|q|q.walls<=WALLS)else{
                self.backpressure=Some("unsupported Source close tier; accepted selection kept");return Ok(());
            };q};
        self.requested=Some(quality);
        if self.metadata.is_none() {
            let Some(memory)=cache.reserve_temporary_cpu(METADATA_BYTES)else{
                self.backpressure=Some("shared close metadata budget; accepted selection kept");return Ok(());
            };
            // Every staging allocation is covered alongside old/current rows.
            // Publish neither the input nor a partially allocated owner on refusal.
            let staged=(||->Result<_>{
                let mut rows=Vec::new();rows.try_reserve_exact(WALLS)?;
                let mut live_plates=Vec::new();live_plates.try_reserve_exact(plates::LIMIT)?;
                let mut pending=Vec::new();pending.try_reserve_exact(2)?;
                let mut kept=Vec::new();kept.try_reserve_exact(FLIGHTS)?;
                let mut boards=Vec::new();boards.try_reserve_exact(boards::CAPACITY)?;
                ensure!(rows.capacity()<=WALLS&&pending.capacity()<=2&&kept.capacity()<=FLIGHTS&&boards.capacity()<=boards::CAPACITY,"actual close metadata capacities");
                Ok((rows,pending,kept,boards,live_plates))
            })();
            let Ok((rows,pending,kept,boards,live_plates))=staged else{
                self.backpressure=Some("close metadata allocation refused; accepted selection kept");return Ok(());
            };
            self.live_plates=live_plates;
            self.rows=rows;self.pending=pending;self.kept=kept;self.boards=boards;self.metadata=Some(memory);
        }
        let quality_changed=self.quality!=Some(quality) || self.street!=Some(street);
        self.street=Some(street);self.quality=Some(quality);
        let active=active&&quality.walls>0;
        if self.epoch != epoch {
            self.cancel_all();
            self.rows.clear();
            if !self.kept.is_empty() { self.grid_revision = self.grid_revision.checked_add(1).context("flight grid revision")?; }
            self.kept.clear();
            self.live_plates.clear();
            renderer.clear_frontage_boards();self.boards.clear();
            self.last_eye = None;
            self.epoch = epoch;
        }
        self.update_boards(epoch,physics,renderer,cache)?;
        let changed = self.rows.iter().any(|r| !r.current(cache));
        let moved = self
            .last_eye
            .is_none_or(|p| (eye[0] - p[0]).hypot(eye[1] - p[1]).hypot(eye[2] - p[2]) >= 3.);
        let view_changed = self.active != active;
        self.active = active;
        if moved || changed || view_changed || quality_changed || revision != self.revision {
            self.last_eye = Some(eye);
            self.revision = revision;
            for r in &mut self.rows {
                r.wanted = false;
            }
            // No modeled resources belong to these authenticated empty rows.
            // Retire them before admitting replacements at the fixed54-row cap.
            selection::retire_empty(&mut self.rows,|r|selection::EmptyRowState{current:r.current(cache),empty:r.source_none,cpu:r.cpu,visible:r.visible,summary:r.summary.is_some(),error:r.error.is_some()})?;
            let select_phase = crate::native_cpu_phase("close_select");
            let views=cache.residents().filter_map(|r|{let p=r.payload.as_ref()?;let source=p.shell.as_ref().ok()?.as_ref()?.close.as_ref().ok()?;Some(selection::View{ticket:r.ticket,source,world:&p.world})});
            let range = selection::Range {
                reach: quality.reach, keep: quality.keep(), limit: quality.walls,
                extend_authored: street.extend_authored,
            };
            let (interests,total)=selection::collect(views,eye,active,range,|ticket,wall|self.rows.iter().any(|r|r.visible&&r.key.ticket==ticket&&r.key.wall==wall&&r.current(cache)))?;
            drop(select_phase);
            self.interest_total=total;
            for (_, ticket, wall, source, world) in interests {
                if let Some(row) = self
                    .rows
                    .iter_mut()
                    .find(|r| r.key.ticket == ticket && r.key.wall == wall && r.current(cache))
                {
                    row.wanted = true;
                    continue;
                }
                if self.rows.len() < WALLS {
                    self.serial = self
                        .serial
                        .checked_add(1)
                        .context("close generation overflow")?;
                    let existing = cache
                        .resident(ticket.tile)
                        .and_then(|r| r.payload.as_ref())
                        .and_then(|p| {
                            p.close.iter().find(|c| {
                                c.primary.key.wall == wall
                                    && Arc::ptr_eq(&c.primary.source, &source)
                            })
                        });
                    self.rows.push(Row {
                        source_none: false,
                        summary: existing.map(|c| Box::new(Summary::new(c))),
                        key: existing.map_or(
                            Key {
                                ticket,
                                wall,
                                generation: self.serial,
                                digest: source.digest,
                            },
                            |c| c.primary.key.clone(),
                        ),
                        source: Arc::downgrade(&source),
                        world: Arc::downgrade(&world),
                        wanted: true,
                        attempt: if existing.is_some() {Attempt::Started} else {Attempt::Ready},
                        visible: false,
                        plate_mask: 0,
                        plate_order: None,
                        error: None,
                        cpu: existing.map_or(0, |c| {
                            c.retained_bytes + 2 * std::mem::size_of::<usize>() + 64
                        }),
                    });
                } else {
                    self.last_eye = None;
                }
            }
        }
        for p in &self.pending {
            if self
                .rows
                .iter()
                .find(|r| r.key == p.key)
                .is_none_or(|r| !r.wanted || !r.current(cache))
            {
                p.cancel.store(true, Ordering::Release);
            }
        }
        // Retire visuals through a complete static page replacement. Authoritative
        // flights/draws stay independently retained until all real actors are clear.
        let mut i = 0;
        while i < self.rows.len() {
            if self.rows[i].wanted && self.rows[i].current(cache) {
                i += 1;
                continue;
            }
            let row = self.rows.remove(i);
            if row.visible && !self.dirty.contains(&row.key.ticket) {
                self.dirty.push(row.key.ticket);
            }
            if row.current(cache) && row.cpu != 0 {
                let p = cache
                    .resident(row.key.ticket.tile)
                    .unwrap()
                    .payload
                    .as_ref()
                    .unwrap();
                let source = row
                    .source
                    .upgrade()
                    .context("close current Source disappeared")?;
                let next = p
                    .close
                    .iter()
                    .filter(|c| c.primary.key != row.key)
                    .cloned()
                    .collect::<Vec<_>>();
                drop(cache.replace_close_bank(row.key.ticket, &source, Arc::new(next))?);
                ensure!(
                    cache.release_fine_cpu_bytes(row.key.ticket, row.cpu),
                    "close retired CPU accounting"
                );
                shades.reconcile(cache, Some(renderer))?;
            }
        }
        let mut supported = Vec::new();
        for k in &self.kept {
            if !physics.can_retire_step(epoch, &k.flight, walker)? {
                supported.push(k.flight.clone());
            }
        }
        let mut supported_boards=Vec::new();
        for b in &self.boards {if b.distance(eye)<=quality.keep()||!physics.can_retire_board(epoch,&b.source,walker)? {supported_boards.push(b.source.clone());}}
        // Admit complete clusters in stable actual eye-distance order. A large
        // prepared tile must not starve every smaller complete wall within it.
        let candidates = cache
            .residents()
            .filter_map(|r| r.payload.as_ref())
            .flat_map(|p| p.close.iter())
            .filter(|c| {
                self.rows
                        .iter()
                        .any(|r| r.key == c.primary.key && r.wanted && r.current(cache))
            })
            .map(|c| {
                let wall = c
                    .primary
                    .source
                    .walls
                    .iter()
                    .find(|w| w.id == c.primary.key.wall)
                    .unwrap();
                let visible = self
                    .rows
                    .iter()
                    .any(|r| r.key == c.primary.key && r.visible);
                (
                    wall.distance(self.last_eye.unwrap_or(eye))
                        .unwrap_or(f64::INFINITY)
                        - if visible { 3. } else { 0. },
                    c.clone(),
                )
            })
            .collect::<Vec<_>>();
        let (selected, deferred) = admission::select(candidates, &supported,&supported_boards,physics.board_capacity());
        let corners = plates::Corners::select(&selected, &self.rows);
        self.admission_deferred = deferred;
        physics.plan_step_sources(epoch,selected.iter().flat_map(|c|c.flights.iter().map(Arc::as_ref)).chain(supported.iter().map(Arc::as_ref)))?;
        let mut planned_boards=supported_boards.clone();
        for c in &selected {for b in &c.boards {if !planned_boards.iter().any(|o|boards::same(o,b)){planned_boards.push(b.clone());}}}
        physics.plan_board_sources(epoch,&planned_boards)?;
        let mut keys = selected
            .iter()
            .map(|c| c.primary.key.clone())
            .collect::<Vec<_>>();
        keys.sort_by(|a, b| {
            a.ticket
                .cmp(&b.ticket)
                .then(a.wall.cmp(&b.wall))
                .then(a.generation.cmp(&b.generation))
        });
        shades.select_close(&keys, cache, renderer)?;
        // One compatible tile replacement. Other still-drawn tile flights stay
        // authoritative until their own complete page replacement succeeds.
        let tickets = cache
            .residents()
            .filter(|r| {
                r.payload.as_ref().is_some_and(|p| !p.close.is_empty())
                    || self
                        .kept
                        .iter()
                        .any(|k| k.flight.key().ticket.tile == r.ticket.tile)
                    || self.dirty.contains(&r.ticket)
            })
            .map(|r| r.ticket)
            .collect::<Vec<_>>();
        for ticket in tickets {
            let p = cache
                .resident(ticket.tile)
                .unwrap()
                .payload
                .as_ref()
                .unwrap();
            let Some(source) = p
                .shell
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .and_then(|s| s.close.as_ref().ok())
            else {
                continue;
            };
            let source = source.clone();
            let complete = selected
                .iter()
                .filter(|c| c.primary.key.ticket == ticket)
                .cloned()
                .collect::<Vec<_>>();
            let ready = shades.uploaded_current(ticket, cache);
            if !ready && !complete.is_empty() {
                self.shade_waiting = Some(ticket);
                self.backpressure = Some(if shades.current_error(ticket).is_some() {
                    "complete source contact shade error (foot_shade.cpu.errors)"
                } else {
                    "complete source contact shade readiness"
                });
            }
            let proposed = if ready {
                complete
            } else {
                p.close
                    .iter()
                    .filter(|c| {
                        self.rows
                            .iter()
                            .any(|r| r.key == c.primary.key && r.visible)
                    })
                    .cloned()
                    .collect()
            };
            let mut flights = self
                .kept
                .iter()
                .filter(|k| {
                    (k.flight.key().ticket.tile != ticket.tile
                        && cache.resident(k.flight.key().ticket.tile).is_some())
                        || supported.iter().any(|f| same(f, &k.flight))
                })
                .map(|k| k.flight.clone())
                .collect::<Vec<_>>();
            for c in &proposed {
                for f in &c.flights {
                    if let Some(i) = flights.iter().position(|o| same(o, f)) {
                        flights[i] = f.clone();
                    } else {
                        flights.push(f.clone());
                    }
                }
            }
            let mut board_sources=self.boards.iter().filter(|b|b.source.key().ticket.tile!=ticket.tile||supported_boards.iter().any(|o|boards::same(o,&b.source))).map(|b|b.source.clone()).collect::<Vec<_>>();
            for c in &proposed {for b in &c.boards {if !board_sources.iter().any(|o|boards::same(o,b)){board_sources.push(b.clone());}}}
            for b in &mut board_sources {if let Some(old)=self.boards.iter().find(|o|boards::same(&o.source,b)){*b=old.source.clone();}}
            if board_sources.len()>physics.board_capacity(){self.backpressure=Some("complete other-page board replacement readiness");continue;}
            if flights.len() > FLIGHTS {
                self.backpressure = Some("complete other-page flight replacement readiness");
                continue;
            }
            let held = self
                .kept
                .iter()
                .filter(|k| {
                    k.flight.key().ticket.tile == ticket.tile
                        && flights.iter().any(|f| same(f, &k.flight))
                        && !proposed
                            .iter()
                            .any(|c| c.primary.key.wall == k.flight.key().wall)
                })
                .collect::<Vec<_>>();
            let mut groups = proposed
                .iter()
                .map(|c| {
                    let mask = if ready {
                        corners.mask(ticket, c.primary.key.wall, &self.live_plates)
                    } else {
                        self.rows.iter().find(|r| r.key == c.primary.key).map_or(0, |r| r.plate_mask)
                    };
                    Group::from_wall(c, mask)
                })
                .collect::<Vec<_>>();
            for k in &held {
                groups.push(Group::held_stair(k.flight.key().wall, &k.draw));
            }
            if cache
                .resident(ticket.tile)
                .is_none_or(|r| r.readiness != sop_world::streaming::Readiness::Fine)
                || !renderer.close_materials_ready()
            {
                continue;
            }
            let old = renderer.close_page_bytes(ticket);
            let changed = proposed.iter().zip(&groups).any(|(c,g)|
                self.rows.iter().any(|r| r.key == c.primary.key && r.plate_mask != g.plate_mask)
            ) || self.rows.iter().any(|r| {
                r.key.ticket == ticket
                    && r.visible != proposed.iter().any(|c| c.primary.key == r.key)
            }) || old == 0 && (!groups.is_empty())
                || self.dirty.contains(&ticket)
                || self
                    .kept
                    .iter()
                    .any(|k| !flights.iter().any(|f| same(f, &k.flight)));
            if !changed {
                continue;
            }
            let expected =
                renderer.close_upload_bytes(ticket, &source, &p.facade_chunks, &groups)?;
            let new_count = groups.iter().map(|g| g.plate_mask.count_ones() as usize).sum::<usize>();
            if self.live_plates.iter().filter(|(t,_)| *t!=ticket).count() + new_count > plates::LIMIT {
                self.backpressure = Some("prior street plate page retirement");
                continue;
            }
            // Reserve enough publication ordinals before any GPU commit.
            self.serial.checked_add(proposed.len() as u64).context("street plate order overflow")?;
            // Candidates use mapped-at-creation buffers. An unsubmitted
            // candidate owns its entire overlap until dropped or published.
            let Some(mut claim) = cache.reserve_temporary_gpu(expected) else {
                self.gpu_wait.get_or_insert((ticket, expected));
                self.backpressure = Some("shared close GPU overlap budget");
                continue;
            };
            let print_count=proposed.iter().map(|c|c.signs.len()).sum::<usize>();
            let staging=if print_count>0{
                // Pay for all seven copies, including the row alignment of small mips.
                let Some(upload)=cache.reserve_temporary_gpu(print_count*(building_close::signs::BYTES+4096)) else{self.backpressure=Some("mapped shop staging");continue;};
                let Some(meta)=cache.reserve_temporary_cpu(sop_render::PageRetirement::BYTES) else{self.backpressure=Some("mapped shop submission");continue;};
                Some((upload,meta))
            }else{None};
            let retirement = if old != 0 {
                let Some(fence) = sop_render::PageRetirement::reserve(cache) else {
                    self.backpressure = Some("close retirement CPU credit");
                    continue;
                };
                Some(fence)
            } else { None };
            let mut board_additions=Vec::new();
            for b in &board_sources {if !self.boards.iter().any(|o|boards::same(&o.source,b)){
                let Some(kept)=boards::Kept::prepare(cache,b.clone())? else {self.backpressure=Some("independent board CPU budget");break;};board_additions.push(kept);
            }}
            if board_additions.len()!=board_sources.iter().filter(|b|!self.boards.iter().any(|o|boards::same(&o.source,b))).count(){continue;}
            let board_draws=board_sources.iter().map(|b|{let kept=self.boards.iter().chain(&board_additions).find(|o|boards::same(&o.source,b)).unwrap();sop_render::frontage_boards::Draw{source:&kept.source,chunks:&kept.chunks}}).collect::<Vec<_>>();
            let sop_render::frontage_boards::Admission::Ready(board_gpu) =
                renderer.prepare_frontage_boards(cache, &board_draws)? else {
                self.backpressure = Some("shared board replacement budget");
                continue;
            };
            let parts_phase = crate::native_cpu_phase("close_parts");
            let prepared = match renderer.prepare_close_page(
                cache,
                ticket,
                &source,
                &cache
                    .resident(ticket.tile)
                    .unwrap()
                    .payload
                    .as_ref()
                    .unwrap()
                    .facade_chunks,
                &groups,
            ) {
                Ok(p) => p.with_frontage_boards(board_gpu).with_signs(self.signs.pin_page(proposed.iter().flat_map(|c|c.signs.iter()))),
                Err(e) => {
                    self.backpressure = Some("complete material/page readiness");
                    tracing::debug!(%e,"close page remains coarse/current");
                    continue;
                }
            };
            drop(parts_phase);
            let mut additions = Vec::new();
            for f in &flights {
                if self.kept.iter().any(|k| Arc::ptr_eq(&k.flight, f)) {
                    continue;
                }
                let draw = f.draw_chunk();
                let bytes =
                    f.retained_bytes() + draw.retained_bytes() + std::mem::size_of::<Kept>();
                let Some(charge) = cache.reserve_temporary_cpu(bytes) else {
                    self.backpressure = Some("independent stair draw CPU budget");
                    break;
                };
                additions.push(Kept {
                    flight: f.clone(),
                    draw,
                    _charge: charge,
                });
            }
            if additions.len()
                != flights
                    .iter()
                    .filter(|f| !self.kept.iter().any(|k| Arc::ptr_eq(&k.flight, f)))
                    .count()
            {
                drop(prepared);
                continue;
            }
            ensure!(prepared.replaces_bytes()==old && prepared.bytes()==expected,
                "close page invoice changed during preparation");
            let next_grid = if !additions.is_empty() || flights.len() != self.kept.len() {
                self.grid_revision.checked_add(1).context("flight grid revision")?
            } else { self.grid_revision };
            if !physics.prepare_close(epoch, &flights,&board_sources, cache, walker)? {
                self.backpressure = Some("actual independent physics source/support readiness");
                continue;
            }
            // The original charge for shared immutable buffers stays on the
            // ticket. Transfer only fresh bytes and fence only the retired ones.
            let shared = prepared.reused_bytes();
            ensure!(cache.add_fine_gpu_from_claim(ticket,expected - shared,&mut claim),
                "close page lost its reserved generation");
            let publish_phase = crate::native_cpu_phase("close_publish");
            prepared.publish();
            if let Some((upload,meta))=staging{renderer.publish_shop_prints(proposed.iter().flat_map(|c|c.signs.iter()),upload,meta);}
            if let Some(fence) = retirement {
                fence.retire(renderer,cache,ticket,old - shared)?;
            }
            if publish_phase.is_some() {
                tracing::info!(?ticket, expected, old, shared, groups = groups.len(), "close page uploads");
            }
            drop(publish_phase);
            self.live_plates.retain(|(t,_)| *t != ticket);
            for g in &groups {
                for (i,p) in g.plates().iter().enumerate() {
                    if g.plate_mask & (1 << i) != 0 {
                        self.live_plates.push((ticket,p.key.clone()));
                    }
                }
            }
            self.dirty.retain(|t| *t != ticket);
            for c in &proposed {
                if !c.labels.streets.is_empty()
                    && let Some(row) = self.rows.iter_mut().find(|r| r.key == c.primary.key)
                    && row.plate_order.is_none() {
                    self.serial += 1;
                    row.plate_order = Some(self.serial);
                }
            }
            for row in &mut self.rows {
                if row.key.ticket == ticket {
                    let published = proposed.iter().zip(&groups).find(|(c,_)| c.primary.key == row.key);
                    row.visible = published.is_some();
                    if !row.visible { row.plate_order = None; }
                    row.plate_mask = published.map_or(0,|(_,g)|g.plate_mask);
                }
            }
            self.kept
                .retain(|k| flights.iter().any(|f| Arc::ptr_eq(f, &k.flight)));
            self.kept.extend(additions);
            self.grid_revision = next_grid;
            self.boards.retain(|b|board_sources.iter().any(|o|boards::same(o,&b.source)));
            self.boards.extend(board_additions);
            self.scene_flights = physics.step_keys().count();

        }
        if self.pending.len() + other_jobs >= 2 || !renderer.close_materials_ready() {
            return Ok(());
        }
        // Withdraw only actors absent from canonical/actual camera or support
        // interests. This transaction is independent of birth-page availability.
        let retained=self.boards.iter().filter(|b|planned_boards.iter().any(|o|boards::same(o,&b.source))).map(|b|b.source.clone()).collect::<Vec<_>>();
        if retained.len()!=self.boards.len(){
            let draws=self.boards.iter().filter(|b|retained.iter().any(|o|boards::same(o,&b.source))).map(|b|sop_render::frontage_boards::Draw{source:&b.source,chunks:&b.chunks}).collect::<Vec<_>>();
            let sop_render::frontage_boards::Admission::Ready(gpu) =
                renderer.prepare_frontage_boards(cache, &draws)? else {
                self.backpressure = Some("shared board withdrawal budget");
                return Ok(());
            };
            if physics.retain_boards(epoch,&retained,walker)?{if let Some(gpu)=gpu{renderer.publish_frontage_boards(gpu);}self.boards.retain(|b|retained.iter().any(|o|boards::same(o,&b.source)));}
        }
        let now = Instant::now();
        if let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r.wanted && r.attempt.due(now) && r.current(cache))
        {
            // Street plates can read any of the nine junction tiles, even
            // when the wall itself is on the surveyed side of the join.
            let home = row.key.ticket.tile;
            let dynamic = assets.inner.dynamic_country().is_some()
                && assets.inner.needs_country_worker(home);
            let country_bytes = if dynamic {
                sop_world::countryside::memory::WORKING_BYTES
            } else { 0 };
            let p = cache.resident(home).unwrap().payload.as_ref().unwrap();
            let pin = p.ground_world_pin_bytes();
            let source = row.source.upgrade().context("close worker source retired")?;
            // These owners can outlive the resident tile. Quote both even
            // though the worker uses Arc pins and never clones their data.
            let prices = worker_prices(pin, source.bytes, country_bytes)?;
            if prices == [None, None] {
                row.attempt = Attempt::Retry(now);
                row.error = Some("close immutable inputs exceed worker ceiling".into());
                return Ok(());
            }
            let Some((required, permit)) = prices.into_iter().flatten()
                .find_map(|bytes| reserve_job(cache, bytes).map(|p| (bytes, p))) else {
                if let [Some(full), None] = prices
                    && full > JOB_BYTES + country_bytes && cache.cpu_headroom() < full {
                    // A dense tile must not starve ordinary walls when only
                    // a smaller job can fit the current shared allowance.
                    row.attempt = Attempt::Retry(now);
                }
                self.backpressure = Some("shared source worker / facade and junction budget");
                return Ok(());
            };
            ensure!(
                cache.owns_temporary_cpu(&permit) && permit.bytes() >= required,
                "close actual shared worker credit"
            );
            let signs=self.signs.clone();
            let reserved = required - country_bytes;
            let scratch = assets.inner.country_scratch(cache, home);
            let world = p.world.clone();
            let key = row.key.clone();
            row.attempt = Attempt::Started;
            let cancel = Arc::new(AtomicBool::new(false));
            self.pending.push(Pending {
                key: key.clone(),
                cancel: cancel.clone(),
            });
            let proxy = proxy.clone();
            let scope = Arc::downgrade(&self.scope);
            runtime.spawn(async move {
                let worker_key = key.clone();
                // The actual child keeps the same charged credit if its awaiting
                // task is cancelled/detached. A detached result drops before its
                // guard; normal publication keeps the outer guard in Finished.
                let worker_guard = permit.clone();
                let result = match tokio::spawn(async move {
                    let result = outcome::classify(async {
                        let country = if dynamic {
                            Some(assets.inner.scoped_country(
                                world.index.clone(), home, cancel.clone(),
                                crate::assets::dynamic_country::Credit::Worker(worker_guard.as_ref()),
                            )?.with_scratch(scratch.as_ref())?)
                        } else { None };
                        let prepared = building_close::prepare_signed(
                            source,
                            worker_key,
                            &world,
                            &Capped(&assets, &cancel, country),
                            &|| cancel.load(Ordering::Acquire),
                            pin,
                            reserved,Some(&signs),
                        ).await?;
                        ensure!(
                            prepared.peak_bytes <= reserved,
                            "actual close input+decode+output exceeds shared reservation"
                        );
                        Ok(prepared)
                    }.await).map_err(bounded);
                    drop(scratch);
                    drop(world);
                    drop(assets);
                    (result, worker_guard)
                })
                .await
                {
                    Ok((result, _worker_guard)) => result,
                    Err(error) => Err(bounded(format!("close worker join: {error}"))),
                };
                let _ = proxy.send_event(Event::CloseFacade(Box::new(Finished {
                    scope,
                    key,
                    result,
                    _permit: permit,
                })));
            });
        }
        Ok(())
    }
    /// Current genuine failures only. Source None never stores an error, while
    /// stale/cancelled completions retain their existing nonfault discard path.
    pub fn first_error(&self, cache: &Cache<PreparedTile>) -> Option<&str> {
        self.rows.iter().filter(|r|r.current(cache)).find_map(|r|r.error.as_deref())
    }
    pub fn status(&self, cache: &Cache<PreparedTile>) -> serde_json::Value {
        serde_json::json!({"error":self.first_error(cache),"high_m":self.quality.map(|q|q.reach),"keep_m":self.quality.map(CloseFacades::keep),"high_walls":self.quality.map(|q|q.walls),"selection_quality":self.quality,"requested_quality":self.requested,"source_wall_envelope":WALLS,"draw_group_envelope":sop_render::close_facades::MAX_GROUPS,"metadata_bytes":self.metadata.as_ref().map_or(0,TemporaryCpu::bytes),"metadata_quote":METADATA_BYTES,"metadata_delta_from_high24":METADATA_BYTES-historical_metadata_bytes(24),"metadata_item_bytes":{"row":std::mem::size_of::<Row>(),"interest":std::mem::size_of::<Interest>(),"key":std::mem::size_of::<Key>(),"group":std::mem::size_of::<Group<'static>>()},"considered_interest":self.interest_total,"published_street_keys":self.live_plates,"pending_jobs":self.pending.len(),"visible_walls":self.rows.iter().filter(|r|r.visible).count(),"admission_deferred":self.admission_deferred,"shade_waiting":self.shade_waiting,"authoritative_flights":self.kept.len(),"authoritative_boards":self.boards.len(),"board_vertex_upload_bytes":self.board_upload_bytes,"boards":self.boards.iter().map(|b|serde_json::json!({"tile":b.source.key().ticket.tile,"wall":b.source.key().wall,"bay":b.source.ordinal(),"outward":b.source.outward(),"pivot":[b.source.centre()[0],b.source.centre()[1]-b.source.half()[1],b.source.centre()[2]],"cpu_reservation":b.charge.bytes(),"gpu_bytes":b.chunks.iter().map(FacadeChunk::bytes).sum::<usize>()})).collect::<Vec<_>>(),"scene_flights":self.scene_flights,"gpu_wait":self.gpu_wait,"backpressure":self.backpressure,"rows":self.rows.iter().map(|r|serde_json::json!({"ticket":r.key.ticket,"wall":r.key.wall,"current_owner":r.current(cache),"wanted":r.wanted,"visible":r.visible,"street_mask":r.plate_mask,"attempted":!matches!(r.attempt,Attempt::Ready),"retry_wait":matches!(r.attempt,Attempt::Retry(_)),"cpu_bytes":r.cpu,"source_none":r.source_none,"complete":r.summary,"error":r.error})).collect::<Vec<_>>()})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

#[cfg(test)]
mod quality_tests{
    use super::*;
    #[test]
    fn exact_world_and_source_pins_can_borrow_without_growing_geometry() {
        let mib = 1024 * 1024;
        assert_eq!(worker_prices(50*mib, 20*mib, 32*mib).unwrap(), [Some(166*mib), None]);
        assert_eq!(worker_prices(25*mib, 12*mib, 0).unwrap(), [Some(101*mib), Some(64*mib)]);
        assert_eq!(worker_prices(320*mib, mib, 0).unwrap(), [None, None]);
        assert!(worker_prices(usize::MAX, 1, 0).is_err());
    }
    #[test]
    fn hlavni_nadrazi_keeps_room_for_plate_inputs_under_pressure() {
        // Tile 60_63 with both the station landmarks and facade source.
        let (world, source) = (50_766_252, 116_774);
        for country in [0, 32 * 1024 * 1024] {
            let quotes = worker_prices(world, source, country).unwrap();
            assert_eq!(quotes, [Some(JOB_BYTES + world + source + country), None]);
            let boundary = JOB_BYTES - building_close::labels::INPUT_PHASE_BYTES - source;
            assert_eq!(worker_prices(boundary, source, country).unwrap()[1], None);
            assert_eq!(worker_prices(boundary - 1, source, country).unwrap()[1], Some(JOB_BYTES + country));
        }
    }
    #[test]
    fn only_failed_or_cancelled_rows_become_schedulable_again() {
        let start = Instant::now();
        let retry = Attempt::Retry(start);
        assert!(Attempt::Ready.due(start));
        assert!(!retry.due(start + Duration::from_millis(4999)));
        assert!(retry.due(start + Duration::from_secs(5)));
        assert!(!Attempt::Started.due(start + Duration::from_secs(60)));
    }
    #[test]
    fn source_max_close_metadata_pays_current_candidate_and_held_group_envelope(){
        assert_eq!(WALLS,54);assert_eq!(FLIGHTS,232);assert_eq!(sop_render::close_facades::MAX_GROUPS,286);
        let delta=METADATA_BYTES-historical_metadata_bytes(24);
        assert!(delta>=(WALLS-24)*(std::mem::size_of::<Row>()+2*std::mem::size_of::<Interest>()+6*std::mem::size_of::<Arc<Complete>>()+std::mem::size_of::<Group<'static>>()+4*std::mem::size_of::<usize>()));
        println!("closeSource54 metadata={}B deltaHigh24={}B Row={} Interest={} Key={} Group={} heldFlights={} jobs2x{}B",METADATA_BYTES,delta,std::mem::size_of::<Row>(),std::mem::size_of::<Interest>(),std::mem::size_of::<Key>(),std::mem::size_of::<Group<'static>>(),FLIGHTS,JOB_BYTES);
    }
}
