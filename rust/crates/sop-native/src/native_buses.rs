//! Complete actual-feed bus owner. Scheduled cars stay with Traffic; actual F
//! transfers the same body to the existing player/Motion owner. This owner keeps
//! Source Car.line captions, waiting-board policy and passenger state.
use crate::{
    native_bus_assets::Prepared,
    native_bus_board::Board,
    native_bus_captions::{self, Lease, Pool},
    native_motion::NativeMotion,
    native_traffic::{BusRefill, NativeTraffic},
    navigation::Navigation,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    buses::{Ride, Start, Starts},
    city_identity::CityActorId,
    network::{DriveEdge, DriveGraph, GraphMemory, NetworkError},
    play::{Game, Ground},
};
use sop_render::{Renderer, bus_service::Instance};
use sop_world::{
    streaming::{Cache, Coverage, NearbyTiles, TileId},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    #[cfg(not(target_arch="wasm32"))]
    Scheduled,
    Initial,
    Refill,
    Waiting,
}
#[cfg(not(target_arch="wasm32"))]
#[path = "native_bus_pilot.rs"]
mod pilot;
#[cfg(not(target_arch="wasm32"))]
#[path = "native_bus_wait.rs"]
pub(crate) mod waiting;
struct Record {
    id: CityActorId,
    route: usize,
    caption: Lease,
    close: bool,
    halt: usize,
}
struct Pending {
    start: Start,
    route: usize,
    caption: Lease,
    origin: Origin,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Landing {
    pub id: CityActorId,
    pub route: usize,
    pub halt: usize,
    pub exit: [f64; 2],
    pub point: [f64; 2],
}
pub struct State {
    pub assets: Arc<Prepared>,
    pub ride: Ride,
    pub board: Board,
    pub pool: Pool,
    pub epoch: u32,
    pub boardings: u64,
    pub alightings: u64,
    pub last_landing: Option<Landing>,
    pub hold: Option<&'static str>,
    pub(crate) restored:Option<CityActorId>,
    restored_close:Option<CityActorId>,
    #[cfg(not(target_arch="wasm32"))]
    pilot: Option<pilot::Dispatch>,
    records: Vec<Record>,
    pending: Option<Pending>,
    // While an indexed lane loads, retain its paid ordered sampler and
    // remaining Source attempts. No route redraw on a cold wall.
    #[cfg(not(target_arch="wasm32"))]
    lane_retry: Option<(Starts,Origin,u8)>,
    pub initial_left: usize,
    rows: Vec<Instance>,
    nearby: NearbyTiles,
    metadata_tiles: Vec<TileId>,
    missing: Vec<[f64; 2]>,
    _rows: Option<sop_world::streaming::TemporaryCpu>,
    _memory: GraphMemory,
}
#[cfg(not(target_arch="wasm32"))]
fn lane_admitted(assets:&Prepared,world:&impl Ground,line:&sop_core::buses::Line,[x,y]:[f64;2])->bool{
    let spec=&assets.models.metadata.bodies[usize::from(line.small())].spec;
    let r=(spec.length/2.+spec.width/2.+2.5).max(8.);
    // The projected lane may belong to a different cell than the route
    // sample. Only a known solid cell or absent survey is a refusal here.
    // Unknown indexed support keeps the ordinary retained constructor.
    if world.placement_cell(x,y)==Some(255){return false}
    [8.,r].into_iter().all(|radius|[-radius,0.,radius].into_iter()
        .all(|dx|[-radius,0.,radius].into_iter().all(|dy|!world.outside_coverage(x+dx,y+dy))))
}

impl State {
    #[cfg(target_arch="wasm32")]
    pub(crate) fn picture_cache_cpu_bytes(&self)->usize{self._rows.as_ref().map_or(0,sop_world::streaming::TemporaryCpu::bytes)}
    pub fn new(assets: Arc<Prepared>, epoch: u32, graph: &DriveGraph) -> Result<Self> {
        Self::with_rows(assets,epoch,graph,None,None)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn for_population(assets: Arc<Prepared>, epoch: u32, graph: &DriveGraph, previous: Option<&Self>) -> Result<Self> {
        let pool = if let Some(old) = previous {
            ensure!(old.pool.owns(&assets.models, graph.budget()), "bus candidate caption model/Graph owner");
            Some(old.pool.clone())
        } else { None };
        Self::with_rows(assets, epoch, graph, None, pool)
    }
    pub fn picture_bytes()->usize{sop_render::bus_service::MAX_INSTANCES*size_of::<Instance>()}
    /// Only actual escaping render rows use this same-Cache owner; semantic
    /// State/Board/claims and every Source Line remain in the SAME Graph.
    #[cfg(target_arch="wasm32")]
    pub fn new_with_shared_pool<T>(assets:Arc<Prepared>,epoch:u32,graph:&DriveGraph,cache:&Cache<T>,rows:sop_world::streaming::TemporaryCpu,pool:Pool)->Result<Self>{
        ensure!(cache.owns_temporary_cpu(&rows)&&rows.bytes()>=Self::picture_bytes(),"bus render rows actual Cache credit");
        ensure!(pool.owns(&assets.models,graph.budget()),"bus shared caption model/Graph owner");
        Self::with_rows(assets,epoch,graph,Some(rows),Some(pool))
    }
    fn with_rows(assets:Arc<Prepared>,epoch:u32,graph:&DriveGraph,rows:Option<sop_world::streaming::TemporaryCpu>,pool:Option<Pool>)->Result<Self>{
        ensure!(
            assets.service.owns(&assets.service.index, graph),
            "bus actual prepared map/graph"
        );
        let bytes = size_of::<Self>()
            + 1024 * size_of::<Record>()
            + if rows.is_none(){Self::picture_bytes()}else{0}
            + 1024 * size_of::<crate::native_bus_board::Due>()
            + 8192 * (size_of::<usize>() + size_of::<sop_world::timetables::buses::StopLine>())
            + 1024 * size_of::<[f64; 2]>()
            + 128 * size_of::<TileId>()
            + 64 * 1024;
        #[cfg(not(target_arch="wasm32"))]
        let bytes = bytes + pilot::Dispatch::reservation(&assets);
        let memory = graph.budget().reserve_memory(bytes)?;
        #[cfg(not(target_arch="wasm32"))]
        let pilot = pilot::Dispatch::new(&assets)?;
        let pool=match pool{Some(pool)=>pool,None=>Pool::with_budget(&assets.models,graph.budget())?};
        Ok(Self {
            pool,
            assets,
            ride: Ride::new(graph),
            board: Board::new(),
            epoch,
            boardings: 0,
            alightings: 0,
            last_landing: None,
            hold: None,
            restored:None,
            restored_close:None,
            #[cfg(not(target_arch="wasm32"))]
            pilot,
            records: Vec::with_capacity(1024),
            pending: None,
            #[cfg(not(target_arch="wasm32"))]
            lane_retry: None,
            initial_left: 3,
            rows: Vec::with_capacity(sop_render::bus_service::MAX_INSTANCES),
            nearby: NearbyTiles::new(128)?,
            metadata_tiles: Vec::with_capacity(128),
            missing: Vec::with_capacity(1024),
            _rows:rows,
            _memory: memory,
        })
    }
    pub fn active(&self) -> bool {
        self.ride.vehicle.is_some()
    }
    pub fn pictures_ready(&self, r: &Renderer) -> bool {
        r.buses_ready(&self.assets.models)
            && self
                .records
                .iter()
                .all(|p| self.pool.ready(&p.caption, r, &self.assets.models))
    }
    pub fn update_board(
        &mut self,
        dt: f64,
        at: [f64; 2],
        eligible: bool,
        #[cfg(not(target_arch="wasm32"))] now: f64,
        stops: &sop_world::timetables::buses::Stops,
        t: &NativeTraffic,
    ) -> Result<bool> {
        let records = &self.records;
        #[cfg(target_arch="wasm32")]
        let (now, schedule) = (0., |_| None);
        #[cfg(not(target_arch="wasm32"))]
        let schedule = |id| {
            let schedule = self.pilot.as_ref()?.schedule_of(id)?;
            let trip = self.assets.service.routes.pilot.as_ref()?.trips().get(schedule.key.trip)?;
            Some((schedule, trip))
        };
        self.board.update(
            dt,
            at,
            eligible,
            stops,
            &self.assets.service.lines,
            t.core_traffic(),
            &|id| records.iter().find(|r| r.id == id).map(|r| r.route),
            now,
            &schedule,
        )
    }
    pub fn rebind(&mut self, epoch: u32) {
        self.epoch = epoch;
    }
    pub fn route_of(&self, id: CityActorId) -> Option<usize> {
        self.records.iter().find(|r| r.id == id).map(|r| r.route)
    }
    pub fn last_halt(&self, id: CityActorId) -> Option<usize> {
        self.records.iter().find(|r| r.id == id).map(|r| r.halt)
    }
    pub fn remember_runs(&mut self, t: &NativeTraffic) {
        #[cfg(not(target_arch="wasm32"))]
        if let Some(pilot) = &mut self.pilot {
            pilot.observe(t.core_traffic());
        }
        for r in &mut self.records {
            if let Some(run) = t.core_traffic().bus_agent(r.id).and_then(|a| a.bus()) {
                r.halt = run.stop;
            }
        }
    }
    pub fn metadata_tiles(&self) -> &[TileId] {
        &self.metadata_tiles
    }
    pub fn spawn_point(&self) -> Option<[f64; 2]> {
        self.pending.as_ref().map(|p| {
            let v = p.start.edge.path().at(p.start.station);
            [v.x, v.y]
        })
    }
    pub fn pending_origin(&self) -> Option<Origin> {
        self.pending.as_ref().map(|p| p.origin)
    }
    pub fn can_select(&self, r: &Renderer) -> bool {
        r.buses_ready(&self.assets.models)
            && self.pending.is_none()
            && self.pool.spare() > 0
            && self.records.len() < 1024
    }
    fn selected(&mut self, start: Start, origin: Origin) -> Result<()> {
        ensure!(
            self.pending.is_none() && self.records.len() < 1024,
            "bus selection capacity/linear pending owner"
        );
        let route = self
            .assets
            .service
            .lines
            .iter()
            .position(|l| Arc::ptr_eq(l, &start.line))
            .context("actual selected source BusLine owner")?;
        let caption = self.pool.reserve(&self.assets.models, route)?;
        ensure!(
            caption.raw_route() == route,
            "actual selected raw bus caption association"
        );
        self.pending = Some(Pending {
            start,
            route,
            caption,
            origin,
        });
        self.hold = Some("caption_preparing");
        Ok(())
    }
    // Source main.ts constructs three bus attempts before ordinary traffic.
    // Failed searches use one attempt. A hit owns its sampled route until
    // captions, the actual ground footprint and road receipts are ready.
    #[cfg(not(target_arch="wasm32"))]
    #[allow(clippy::too_many_arguments, reason="Existing candidate Traffic, road receipts, renderer and Source draws")]
    pub fn initial_population(
        &mut self,
        traffic: &mut NativeTraffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        renderer: &Renderer,
        edges: &[Arc<DriveEdge>],
        at: [f64; 2],
        random: &mut dyn FnMut() -> f64,
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<bool> {
        if self.initial_left == 0 { return Ok(true); }
        ensure!(!traffic.initialized(), "initial buses follow an already populated city");
        traffic.prepare_buses(&nav.drive)?;
        while self.initial_left > 0 {
            if self.pending.is_none() {
                if !self.can_select(renderer) { return Ok(false); }
                let mut avoid = |x, y| sop_core::buses::life_spot(world, at, [x, y], 25.);
                if !self.select_random(traffic.core_traffic(), &nav.drive, edges, random, world, &mut avoid, Origin::Initial)? {
                    self.initial_left -= 1;
                    continue;
                }
            }
            ensure!(self.pending_origin() == Some(Origin::Initial), "foreign pending bus in startup");
            if !support(self.pending_region().context("startup bus footprint")?) {
                self.hold = Some("spawn_world_preparing");
                return Ok(false);
            }
            self.missing.clear();
            self.metadata_tiles.clear();
            if self.publish_pending(traffic, nav, coverage, world, renderer, random)?.is_none() {
                // A newly resident solid lane has no more IO to wake startup.
                if self.pending.is_none() { continue; }
                return Ok(false);
            }
        }
        Ok(true)
    }
    #[allow(clippy::too_many_arguments,reason="Physical lane support and the Source route predicate have distinct inputs")]
    pub fn select_random(
        &mut self,
        t: &sop_core::traffic::Traffic,
        g: &DriveGraph,
        edges: &[Arc<DriveEdge>],
        random: &mut dyn FnMut() -> f64,
        #[cfg(not(target_arch="wasm32"))] world: &impl Ground,
        avoid: &mut dyn FnMut(f64, f64) -> bool,
        origin: Origin,
    ) -> Result<bool> {
        ensure!(
            self.pending.is_none() && self.records.len() < 1024 && self.pool.spare() > 0,
            "bus selection required resources"
        );
        let lines = &self.assets.service.lines;
        #[cfg(not(target_arch="wasm32"))]
        let lines = self.pilot.as_ref().map_or(lines, |p| &p.ambient);
        #[cfg(not(target_arch="wasm32"))]
        let (starts,mut remaining)=match self.lane_retry.take(){
            Some((starts,prior,left))=>{
                ensure!(prior==origin,"bus lane search changed origin");
                (starts,left)
            }
            None=>(Starts::prepare(g,lines,edges)?,12),
        };
        #[cfg(target_arch="wasm32")]
        let starts = Starts::prepare(g, lines, edges)?;
        let mut ok = |x, y| {
            avoid(x, y)
                && !t
                    .agents()
                    .iter()
                    .any(|a| {
                        let [cx, cy] = a.spawn_spacing_point(origin == Origin::Initial);
                        (cx - x).hypot(cy - y) < 20.
                    })
        };
        let mut running = |line: &sop_core::buses::Line, along: f64| {
            t.agents().iter().filter_map(|a| a.bus()).any(|r| {
                r.line.reference == line.reference
                    && r.line.destination == line.destination
                    && (r.along - along).abs() < 400.
            })
        };
        #[cfg(not(target_arch="wasm32"))]
        let start=starts.random_admitted(g,random,&mut ok,&mut running,&mut remaining,&mut |line,p|lane_admitted(&self.assets,world,line,p))?;
        #[cfg(target_arch="wasm32")]
        let start=starts.random(g,random,&mut ok,&mut running)?;
        if let Some(start) = start {
            #[cfg(not(target_arch="wasm32"))]
            let point=start.edge.path().at(start.station);
            self.selected(start, origin)?;
            #[cfg(not(target_arch="wasm32"))]
            if world.placement_cell(point.x,point.y).is_none(){
                self.lane_retry=Some((starts,origin,remaining));
            }
            return Ok(true);
        }
        Ok(false)
    }
    #[allow(clippy::too_many_arguments,reason="Waiting calls validate the snapped lane as well as the timetable location")]
    pub fn select_at(
        &mut self,
        t: &sop_core::traffic::Traffic,
        g: &DriveGraph,
        line: usize,
        along: f64,
        edges: &[Arc<DriveEdge>],
        #[cfg(not(target_arch="wasm32"))] world: &impl Ground,
        avoid: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<bool> {
        let source = self
            .assets
            .service
            .lines
            .get(line)
            .context("actual waiting bus line")?
            .clone();
        // Source draws the waiting choice and distance before rejecting 227.
        if self.assets.service.routes.pilot.is_some() && source.reference == "227" {
            return Ok(false);
        }
        let starts = Starts::for_stop(g, edges)?;
        let mut ok = |x, y| {
            avoid(x, y)
                && !t
                    .agents()
                    .iter()
                    .any(|a| (a.vehicle().car.x - x).hypot(a.vehicle().car.y - y) < 20.)
        };
        #[cfg(not(target_arch="wasm32"))]
        let start=starts.at_admitted(g,source,along,f64::INFINITY,&mut ok,&mut |line,p|lane_admitted(&self.assets,world,line,p))?;
        #[cfg(target_arch="wasm32")]
        let start=starts.at(g,source,along,f64::INFINITY,&mut ok)?;
        if let Some(start) = start {
            self.selected(start, Origin::Waiting)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    pub fn caption_work(
        &mut self,
        cache: &Cache<PreparedTile>,
    ) -> Result<Option<native_bus_captions::Work>> {
        let Some(p) = &self.pending else {
            return Ok(None);
        };
        if !self.pool.needs_work(&p.caption) {
            return Ok(None);
        }
        let Some(cpu) =
            cache.reserve_temporary_cpu(sop_world::models::bus_service::CAPTION_PEAK_BYTES)
        else {
            self.hold = Some("caption_cpu_budget");
            return Ok(None);
        };
        Ok(Some(self.pool.work(
            &p.caption,
            self.assets.models.clone(),
            cpu,
        )?.keep_owner(self.assets.clone())?))
    }
    pub fn caption_complete(&mut self, c: native_bus_captions::Completed) -> Result<bool> {
        self.pool.complete(c)
    }
    pub fn cancel_pending_for_arrival(&mut self) {
        #[cfg(not(target_arch="wasm32"))]
        if let Some(pilot) = &mut self.pilot {
            pilot.cancel_pending();
        }
        self.pending = None;
        #[cfg(not(target_arch="wasm32"))]
        {self.lane_retry=None;}
        self.board.clear_arrival();
        self.hold = None;
    }
    pub fn reap(&mut self, t: &NativeTraffic, m: &NativeMotion, owned:Option<CityActorId>) {
        self.records
            .retain(|r| t.vehicle(r.id).is_some() || m.vehicle(r.id).is_some() || owned==Some(r.id));
    }
    #[cfg(not(target_arch="wasm32"))]
    fn resolve_projected_lane(&mut self,world:&impl Ground){
        if self.lane_retry.is_none(){return}
        let Some([x,y])=self.spawn_point()else{return};
        match world.placement_cell(x,y){
            // No bus has been constructed yet. Release only this pending
            // caption and continue the original twelve-attempt cursor.
            Some(255)=>{self.pending=None;self.hold=None;}
            Some(_)=>self.lane_retry=None,
            None=>{}
        }
    }
    pub fn pending_region(&self)->Option<[[f64;2];2]>{
        let p=self.pending.as_ref()?;let at=p.start.edge.path().at(p.start.station);
        let spec=&self.assets.models.metadata.bodies[usize::from(p.start.line.small())].spec;
        let radius=(spec.length/2.+spec.width/2.+2.5).max(8.);
        Some([[at.x-radius,at.y-radius],[at.x+radius,at.y+radius]])
    }
    fn source_support(&self, world: &impl Ground) -> bool {
        let Some(p) = &self.pending else {
            return false;
        };
        let at = p.start.edge.path().at(p.start.station);
        let spec = &self.assets.models.metadata.bodies[usize::from(p.start.line.small())].spec;
        let radius = (spec.length / 2. + spec.width / 2. + 2.5).max(8.);
        [-radius, 0., radius].into_iter().all(|dx| {
            [-radius, 0., radius]
                .into_iter()
                .all(|dy| world.ready(at.x + dx, at.y + dy))
        }) && sop_core::support::untracked_cell(world, at.x, at.y).is_some_and(|cell| cell != 255)
    }
    fn node_ready(
        nav: &Navigation,
        coverage: &Coverage,
        nearby: &mut NearbyTiles,
        missing: &mut Vec<[f64; 2]>,
        wanted: &mut Vec<TileId>,
        e: &DriveEdge,
    ) -> Result<(), NetworkError> {
        let p = e.path().at(e.path().length());
        if coverage.at([p.x, p.y]).is_none() {
            return Err(NetworkError::Limit(
                "bus road endpoint outside available map",
            ));
        }
        coverage
            .around([p.x, p.y], 30., nearby)
            .map_err(|_| NetworkError::Limit("bus node metadata query"))?;
        for &(_, tile) in nearby.entries() {
            if !wanted.contains(&tile) {
                if wanted.len() == 128 {
                    return Err(NetworkError::Limit(
                        "bus metadata interest exceeds shared128-tile bound",
                    ));
                }
                wanted.push(tile);
            }
        }
        if nav.near(nearby).is_err() {
            if missing.len() < missing.capacity() && !missing.contains(&[p.x, p.y]) {
                missing.push([p.x, p.y]);
            }
            return Err(NetworkError::Invalid("bus road receipts preparing"));
        }
        Ok(())
    }
    /// Validate every actual selection endpoint before drawing a Source start.
    /// Accepted rows remain immutable; this only borrows existing receipts and
    /// records genuine missing tiles in the already paid navigation room.
    #[cfg(target_arch="wasm32")]
    pub(crate) fn selection_ready(&mut self,nav:&Navigation,coverage:&Coverage,edges:&[Arc<DriveEdge>])->Result<bool>{
        let mut ready=true;
        for edge in edges{
            match Self::node_ready(nav,coverage,&mut self.nearby,&mut self.missing,&mut self.metadata_tiles,edge){
                Ok(())=>{},
                Err(NetworkError::Invalid("bus road receipts preparing"))=>ready=false,
                Err(error)=>return Err(error.into()),
            }
        }
        self.hold=(!ready).then_some("road_metadata_preparing");
        Ok(ready)
    }
    pub fn prepare_navigation(
        &mut self,
        t: &mut NativeTraffic,
        nav: &Navigation,
        coverage: &Coverage,
        dt: f64,
    ) -> Result<()> {
        ensure!(
            self.assets
                .service
                .owns(&self.assets.service.index, &nav.drive),
            "bus active map/graph identity"
        );
        self.missing.clear();
        self.metadata_tiles.clear();
        let near = &mut self.nearby;
        let missing = &mut self.missing;
        let wanted = &mut self.metadata_tiles;
        t.preflight_bus_frame(&nav.drive, dt, &mut |_, e| {
            Self::node_ready(nav, coverage, near, missing, wanted, e)
        })?;
        self.refresh_metadata_interest(coverage)?;
        Ok(())
    }
    fn refresh_metadata_interest(&mut self, coverage: &Coverage) -> Result<()> {
        for at in &self.missing {
            coverage.around(*at, 30., &mut self.nearby)?;
            for (_, tile) in self.nearby.entries() {
                if !self.metadata_tiles.contains(tile) {
                    ensure!(
                        self.metadata_tiles.len() < 128,
                        "bus metadata interest exceeds shared128-tile bound"
                    );
                    self.metadata_tiles.push(*tile);
                }
            }
        }
        Ok(())
    }
    fn constructor_ready(
        &mut self,
        t: &mut sop_core::traffic::Traffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        r: &Renderer,
    ) -> Result<bool> {
        let Some(p) = &self.pending else {
            return Ok(false);
        };
        if !self.pool.ready(&p.caption, r, &self.assets.models) {
            self.hold = Some("caption_preparing");
            return Ok(false);
        }
        if !self.source_support(world) {
            self.hold = Some("spawn_world_preparing");
            return Ok(false);
        }
        let near = &mut self.nearby;
        let missing = &mut self.missing;
        let wanted = &mut self.metadata_tiles;
        match t.preflight_bus_start(&nav.drive, &p.start, &mut |e| {
            Self::node_ready(nav, coverage, near, missing, wanted, e)
        }) {
            Ok(()) => {
                self.hold = None;
                Ok(true)
            }
            Err(NetworkError::Invalid("bus road receipts preparing")) => {
                self.hold = Some("road_metadata_preparing");
                self.refresh_metadata_interest(coverage)?;
                Ok(false)
            }
            Err(NetworkError::Limit(_)) => {
                self.hold = Some("source_route_work_limit");
                Ok(false)
            }
            Err(e) => Err(e.into()),
        }
    }
    fn adopted(&mut self, id: CityActorId, route: usize, caption: Lease, origin: Origin) {
        if origin == Origin::Initial {
            self.initial_left -= 1;
        }
        self.records.push(Record {
            id,
            route,
            caption,
            close: false,
            halt: 0,
        });
        self.hold = None;
    }
    pub fn publish_pending(
        &mut self,
        t: &mut NativeTraffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        r: &Renderer,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Option<CityActorId>> {
        if self
            .pending
            .as_ref()
            .is_none_or(|p| !matches!(p.origin, Origin::Initial | Origin::Waiting))
        {
            return Ok(None);
        }
        #[cfg(not(target_arch="wasm32"))]
        self.resolve_projected_lane(world);
        if !self.constructor_ready_core_native(t, nav, coverage, world, r)? {
            return Ok(None);
        }
        let pending = self.pending.take().unwrap();
        let Pending {
            start,
            route,
            caption,
            origin,
        } = pending;
        let id = t.admit_bus(&nav.drive, start, world, random)?;
        self.adopted(id, route, caption, origin);
        Ok(Some(id))
    }
    fn constructor_ready_core_native(
        &mut self,
        t: &mut NativeTraffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        r: &Renderer,
    ) -> Result<bool> {
        let Some(p) = &self.pending else {
            return Ok(false);
        };
        if !self.pool.ready(&p.caption, r, &self.assets.models) {
            self.hold = Some("caption_preparing");
            return Ok(false);
        }
        if !self.source_support(world) {
            self.hold = Some("spawn_world_preparing");
            return Ok(false);
        }
        let near = &mut self.nearby;
        let missing = &mut self.missing;
        let wanted = &mut self.metadata_tiles;
        match t.preflight_bus_start(&nav.drive, &p.start, &mut |e| {
            Self::node_ready(nav, coverage, near, missing, wanted, e)
        }) {
            Ok(()) => {
                self.hold = None;
                Ok(true)
            }
            Err(NetworkError::Invalid("bus road receipts preparing")) => {
                self.hold = Some("road_metadata_preparing");
                self.refresh_metadata_interest(coverage)?;
                Ok(false)
            }
            Err(NetworkError::Limit(_)) => {
                self.hold = Some("source_route_work_limit");
                Ok(false)
            }
            Err(e) => Err(e.into()),
        }
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn preflight_refill(&mut self, nav: &Navigation, coverage: &Coverage, at: [f64; 2]) -> Result<(), NetworkError> {
        nav.preflight_traffic_edges(coverage, at, 330., &mut self.nearby)?;
        Ok(())
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Source refill phase, real world/renderer and protected identities"
    )]
    pub fn refill(
        &mut self,
        t: &mut sop_core::traffic::Traffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        r: &Renderer,
        #[cfg(not(target_arch="wasm32"))] at: [f64; 2],
        #[cfg(target_arch="wasm32")] edges: &[Arc<DriveEdge>],
        random: &mut dyn FnMut() -> f64,
        avoid: &mut dyn FnMut(f64, f64) -> bool,
        protected: usize,
    ) -> Result<BusRefill> {
        #[cfg(not(target_arch="wasm32"))]
        if self.pending_origin()==Some(Origin::Refill){self.resolve_projected_lane(world);}
        if let Some(p) = &self.pending {
            if p.origin != Origin::Refill {
                return Ok(BusRefill::Pending);
            }
        } else {
            use sop_core::vehicle::FourWheelClass;
            if t.agents().iter().filter(|a| a.vehicle().car.four_wheel().is_some_and(|c| {
                matches!(c.class, FourWheelClass::Bus | FourWheelClass::Minibus)
            })).nth(2).is_some() {
                return Ok(BusRefill::Complete(None));
            }
            if !self.can_select(r) {
                self.hold = Some("bus_resource_preparing");
                return Ok(BusRefill::Pending);
            }
            // The browser supplies its existing borrowed edge bank. Native
            // materializes the same validated order only for a fresh draw.
            #[cfg(not(target_arch="wasm32"))]
            let edges = &nav.traffic_edges(coverage, at, &mut self.nearby)?;
            if !self.select_random(t, &nav.drive, edges, random, #[cfg(not(target_arch="wasm32"))] world, avoid, Origin::Refill)? {
                return Ok(BusRefill::Complete(None));
            }
        }
        if !self.constructor_ready(t, nav, coverage, world, r)? {
            return Ok(BusRefill::Pending);
        }
        self.publish_life(t, nav, world, random, protected)
    }

    fn publish_life(
        &mut self,
        t: &mut sop_core::traffic::Traffic,
        nav: &Navigation,
        world: &impl Ground,
        random: &mut dyn FnMut() -> f64,
        protected: usize,
    ) -> Result<BusRefill> {
        t.preflight_bus(&nav.drive)?;
        if t.available_ids() <= protected {
            self.hold = Some("protected_person_capacity");
            return Ok(BusRefill::Pending);
        }
        let p = self.pending.take().unwrap();
        let Pending {
            start,
            route,
            caption,
            origin,
        } = p;
        let id = t.add_bus(&nav.drive, start, random)?;
        let v = t.vehicle_mut(id).unwrap();
        v.support.track(world, v.car.x, v.car.y);
        self.adopted(id, route, caption, origin);
        Ok(BusRefill::Complete(Some(id)))
    }
    pub fn boardable(
        &self,
        g: &Game,
        t: &NativeTraffic,
        r: &Renderer,
    ) -> Result<Option<CityActorId>> {
        if g.driving || g.boarding.active() || g.paused || self.active() {
            return Ok(None);
        }
        let id = self
            .ride
            .boardable(t.core_traffic(), [g.walker.x, g.walker.y])?;
        Ok(id.filter(|id| {
            self.records
                .iter()
                .find(|p| p.id == *id)
                .is_some_and(|p| self.pool.ready(&p.caption, r, &self.assets.models))
        }))
    }
    pub fn board(
        &mut self,
        g: &Game,
        t: &mut NativeTraffic,
        r: &Renderer,
        id: CityActorId,
    ) -> Result<()> {
        ensure!(
            self.boardable(g, t, r)? == Some(id) && self.boardings < u64::MAX,
            "bus actual boarding/resources"
        );
        t.board_bus(&mut self.ride, id, [g.walker.x, g.walker.y])?;
        self.boardings += 1;
        Ok(())
    }
    pub fn leave(&mut self, t: &mut NativeTraffic, landing: Option<Landing>) -> Result<()> {
        ensure!(self.alightings < u64::MAX, "bus alighting sequence");
        t.leave_bus(&mut self.ride)?;
        self.alightings += 1;
        self.last_landing = landing;
        Ok(())
    }
    pub fn interrupted(&mut self, t: &mut NativeTraffic) -> Result<(), NetworkError> {
        if self.active() {
            t.leave_bus(&mut self.ride)?;
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual retained body/caption owners and Source view flags"
    )]
    pub fn update_pictures(
        &mut self,
        r: &mut Renderer,
        t: &NativeTraffic,
        m: &NativeMotion,
        _world: &impl Ground,
        camera: sop_core::Camera,
        detail: bool,
        reach: f64,
        night: bool,
        driving: bool,
        owned:Option<(CityActorId,&sop_core::driving::Car,sop_core::presentation::Transform,bool)>,
        cockpit:Option<CityActorId>,
        #[cfg(not(target_arch="wasm32"))] visible: &impl Fn(&sop_core::traffic::CityVehicle) -> bool,
        pack:&mut impl FnMut(CityActorId,[f64;2],u32)->Result<u32>,
    ) -> Result<()> {
        if !r.buses_ready(&self.assets.models) {
            return Ok(());
        }
        ensure!(
            sop_render::near_city_cars::source_car_reach(reach,detail,cockpit.is_some()),
            "Source bus detail tier reach"
        );
        ensure!(cockpit.is_none_or(|id|owned.is_some_and(|p|p.0==id&&!p.3)),"Bus cockpit actual seated owner");
        #[cfg(target_arch="wasm32")]
        let visible = |_: &sop_core::traffic::CityVehicle| true;
        use sop_render::city_cars::fleet::{Mode, View};
        let fleet = View { eye: camera.eye, detail, reach };
        self.reap(t, m,owned.map(|v|v.0));
        self.rows.clear();
        for rec in &mut self.records {
            let (c, mode, transform, driver) = if let Some((id,c,pose,driver))=owned.filter(|v|v.0==rec.id) {
                let _=id;(c,Mode::owned(driving),pose,driver)
            }else if let Some(v)=t.vehicle(rec.id){
                if !visible(v) { rec.close = false; continue; }
                let pose=t.poses().iter().find(|p|p.id==rec.id).map(|p|p.transform).context("bus actual Traffic picture")?;
                (&v.car,Mode::Service,pose,true)
            }else if let Some(v)=m.vehicle(rec.id){
                if !visible(v) { rec.close = false; continue; }
                let pose=m.loose().iter().find(|p|p.vehicle().id()==rec.id).and_then(|p|p.retained_transform()).context("bus actual loose picture")?;
                (&v.car,Mode::Loose,pose,v.crashed_driver())
            }else{continue};
            let kind=match c.body_key(){"bus"=>0,"minibus"=>1,_=>anyhow::bail!("bus record changed actual body class")};
            let model = transform.render_matrix_f64().to_cols_array_2d();
            let close = fleet.close(c, mode, rec.close, cockpit == Some(rec.id));
            rec.close = close;
            let ready = self.pool.ready(&rec.caption, r, &self.assets.models);
            let slot = ready.then_some(rec.caption.slot() as u32);
            let lamps = mode.lamps(c, night) + if c.burnt == Some(true) { 128 } else { 0 };
            let base = Instance {
                dents:sop_render::city_cars::near::dents::Dents::from_car(c),
                id: rec.id.encoded(),
                kind,
                surface: if close { 1 } else { 0 },
                slot,
                route: rec.caption.route(),
                lamps:pack(rec.id,[c.x,c.y],lamps)?,
                model,
                doors: c.door.map_or([0.; 4], |d| d[..4].try_into().unwrap()),
            };
            self.rows.push(base);
            if close {
                if cockpit!=Some(rec.id){self.rows.push(Instance { surface: 2, ..base });}
                if driver {
                    self.rows.push(Instance { surface: 3, ..base });
                }
            }
            if ready && c.burnt != Some(true) {
                for surface in 4..=if close && kind==0{7}else{6} {
                    self.rows.push(Instance { surface, ..base });
                }
            }
        }
        // Source saves do not retain Car.line. An actual restored Bus has its
        // authentic body/driver anchor with blank boards, never a fake BusRun.
        // A hidden loose bus retains its restoration lease and blank boards.
        let previous = self.restored_close.take();
        if let Some(id)=self.restored.filter(|id|!self.records.iter().any(|r|r.id==*id))
            && (owned.is_some_and(|v| v.0 == id) || m.vehicle(id).is_none_or(visible))
        {
            let actual=owned.filter(|v|v.0==id).map(|p|(p.1,p.2,p.3)).or_else(||m.vehicle(id).and_then(|v|m.loose().iter().find(|p|p.vehicle().id()==id).and_then(|p|p.retained_transform()).map(|pose|(&v.car,pose,false))));
            if let Some((c,pose,driver))=actual{
                let restored=sop_render::bus_service::restored_picture_after(sop_render::bus_service::RestoredInput{
                    id,car:c,pose,controlled:driving && owned.is_some_and(|p|p.0==id),driver,camera,detail,reach,night,cockpit,
                }, previous == Some(id))?;
                if restored[0].is_some_and(|row| row.surface == 1) {
                    self.restored_close = Some(id);
                }
                for mut row in restored.into_iter().flatten(){row.lamps=pack(id,[c.x,c.y],row.lamps)?;self.rows.push(row);}
            }else{self.restored=None;}
        }
        ensure!(
            self.rows.len() <= sop_render::bus_service::MAX_INSTANCES,
            "bus picture actual body capacity"
        );
        r.update_buses_cockpit(&self.assets.models, &self.rows,cockpit.map(CityActorId::encoded))?;
        self.pool.upload_turn(r, &self.assets.models)?;
        Ok(())
    }
}
