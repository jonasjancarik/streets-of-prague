//! Runnable native ordinary traffic, using the shared source controller/identity.
//! Main owns graph receipts, ready body assets, camera visibility and update order.
//! NativeKnownActors omits signals, city parked cars, crowd, trams, responders and
//! furniture explicitly; it is not a receipt for the full source world population.
//! Supply the host-wide 1024-slot CityIds clone; this owner never creates an
//! allocator. A pending body/world candidate blocks its batch without rerolling.
//! Existing cars can move, but population timers freeze until that batch resumes.
//! A resumed batch queries newly supplied ordered receipts for later candidates;
//! this native readiness interruption does not claim global source RNG parity.
//! Fatal errors can follow partial core movement and latch: stop the host's
//! traffic path, report the error, and retire/recreate deliberately; never retry.
use serde::Serialize;
use sop_core::{
    city_identity::{CityActorId, CityIds},
    driving::Car,
    interaction::distance,
    network::{DriveEdge, DriveGraph, NetworkError},
    play::{Game, Ground},
    traffic::{
        self, AdmissionGate, CarKey, CarMode, ControllerInputs, ControllerLimits, ExternalCar,
        Obstacle, ObstacleBuffer, ObstacleKind, SignalProvider, SpawnCandidate, SpawnKind,
        SpawnOutcome, SpawnSampler, Traffic, TrafficEvent, TrafficLimits,
    },
    vehicle::FourWheelClass,
};
use std::sync::Arc;

const LIFE_RADIUS: f64 = 330.;
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Profile {
    NativeKnownActors,
}
#[derive(Clone, Copy)]
pub struct Density {
    pub graphics: f64,
    pub country: f64,
    pub quiet: bool,
}
/// A missing query is never represented by a known-empty street list. Query is
/// invoked only when a scheduled batch actually constructs a new SpawnSampler,
/// including after a pending candidate admits and has further attempts left.
/// The provider validates all ordered receipts and bounds its own allocation
/// before returning. Candidate duplicates and receipt order must be preserved.
pub enum Candidates<'a> {
    Ready(&'a [Arc<DriveEdge>]),
    Query(&'a mut dyn FnMut() -> Result<Vec<Arc<DriveEdge>>, NetworkError>),
}
impl Candidates<'_> {
    fn load(&mut self, cap: usize) -> Result<Vec<Arc<DriveEdge>>, NetworkError> {
        let values = match self {
            Self::Ready(values) => {
                if values.len() > cap {
                    return Err(NetworkError::Limit("native traffic candidate references"));
                }
                values.to_vec()
            }
            Self::Query(query) => query()?,
        };
        if values.len() > cap || values.capacity() > cap {
            return Err(NetworkError::Limit("native traffic candidate references"));
        }
        Ok(values)
    }
}
pub struct Frame<'a> {
    pub game: &'a Game,
    pub dt: f64,
    pub clock: f64,
    pub density: Density,
    /// Source tile flattening order and duplicates; never graph.edges() order.
    pub edges: Candidates<'a>,
    pub offscreen: &'a mut dyn FnMut(f64, f64) -> bool,
    pub profile: Profile,
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub agents: usize,
    pub circles: usize,
    pub query_cells: usize,
    pub events: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            agents: 1024,
            circles: 8192,
            query_cells: 4096,
            events: 2048,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Held {
    Paused,
    Ground,
    Uninitialized,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub held: Option<Held>,
    pub spawned: usize,
    pub recycled: usize,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Recycle {
    JamOrDistance,
    Surplus,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Event {
    Controller(TrafficEvent),
    Spawned(CityActorId),
    Recycled { actor: CityActorId, reason: Recycle },
}
/// Source Honk is emitted before that agent's route moves. Audio must not use
/// a later render pose or lose the actual origin when an actor retires.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct HonkOrigin {
    pub id: CityActorId,
    pub x: f64,
    pub y: f64,
    pub class: FourWheelClass,
}
/// Owned compact render input. Traffic Car's Physical origin is not updated by
/// route motion: current x/y/h plus tracked support are authoritative here.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pose {
    pub id: CityActorId,
    pub class: FourWheelClass,
    /// Linear RGB, source #RRGGBB decoded once per city-ID generation; alpha1.
    pub paint: [f32; 4],
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub height: f64,
    pub level: Option<i32>,
    pub vx: f64,
    pub vy: f64,
    pub braking: bool,
}
struct Pending {
    candidate: SpawnCandidate,
    gate: Option<AdmissionGate>,
}
#[derive(Clone, Copy)]
enum BatchKind {
    Initial,
    Refill,
}
struct Batch {
    kind: BatchKind,
    remaining: usize,
}
#[derive(Clone, Copy)]
struct Circle {
    cell: [i32; 2],
    order: usize,
    value: Obstacle,
}
struct Snapshot {
    circles: Vec<Circle>,
    cap: usize,
    query_cap: usize,
}
impl Snapshot {
    fn new(limits: Limits) -> Self {
        Self {
            circles: Vec::with_capacity(limits.circles),
            cap: limits.circles,
            query_cap: limits.query_cells,
        }
    }
    fn push(&mut self, value: Obstacle) -> Result<(), NetworkError> {
        if self.circles.len() >= self.cap {
            return Err(NetworkError::Limit("native traffic circles"));
        }
        let cell = cell(value.x, value.y)?;
        self.circles.push(Circle {
            cell,
            order: self.circles.len(),
            value,
        });
        Ok(())
    }
    fn car(
        &mut self,
        car: &Car,
        key: CarKey,
        z: Option<f64>,
        player: bool,
    ) -> Result<(), NetworkError> {
        let shape = car.dimensions();
        let radius = shape.width / 2. + 0.02;
        let n = 3_usize.max(((shape.length - 2. * radius) / (2. * radius)).ceil() as usize + 1);
        if ![car.x, car.y, car.h, car.vx, car.vy, radius]
            .into_iter()
            .all(f64::is_finite)
            || radius <= 0.
            || n > 32
            || z.is_some_and(|v| !v.is_finite())
        {
            return Err(NetworkError::Invalid("native foreground car"));
        }
        let end = shape.length / 2. - radius;
        let (cs, sn) = (car.h.cos(), car.h.sin());
        for i in 0..n {
            let offset = -end + 2. * end * i as f64 / (n - 1) as f64;
            self.push(Obstacle {
                x: car.x + cs * offset,
                y: car.y + sn * offset,
                z,
                r: radius,
                vx: car.vx,
                vy: car.vy,
                kind: if player {
                    ObstacleKind::Player
                } else {
                    ObstacleKind::Car
                },
                car_key: Some(key),
                piece_key: None,
            })?;
        }
        Ok(())
    }
    fn finish(&mut self) {
        self.circles.sort_unstable_by_key(|c| (c.cell, c.order));
    }
    fn near(&self, p: [f64; 2], radius: f64, out: &mut ObstacleBuffer) -> Result<(), NetworkError> {
        if !radius.is_finite() || radius < 0. {
            return Err(NetworkError::Invalid("native traffic radius"));
        }
        let lo = cell(p[0] - radius, p[1] - radius)?;
        let hi = cell(p[0] + radius, p[1] + radius)?;
        let count = (i64::from(hi[0]) - i64::from(lo[0]) + 1)
            .checked_mul(i64::from(hi[1]) - i64::from(lo[1]) + 1)
            .filter(|n| *n >= 0 && *n as u64 <= self.query_cap as u64)
            .ok_or(NetworkError::Limit("native traffic query cells"))?;
        let _ = count;
        // Source SpatialHash.near: cell i outer, j inner, insertion order per cell.
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                let key = [i, j];
                let at = self.circles.partition_point(|c| c.cell < key);
                for c in &self.circles[at..] {
                    if c.cell != key {
                        break;
                    }
                    out.push(c.value)?;
                }
            }
        }
        Ok(())
    }
}
fn cell(x: f64, y: f64) -> Result<[i32; 2], NetworkError> {
    // Keep both cell coordinates within +/-60000: the source's packed
    // i*131072+j hash is collision-free throughout this admitted domain.
    if ![x, y]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 600_000.)
    {
        return Err(NetworkError::Invalid("native traffic point"));
    }
    Ok([(x / 10.).floor() as i32, (y / 10.).floor() as i32])
}

pub struct NativeTraffic {
    traffic: Traffic,
    limits: Limits,
    snapshot: Snapshot,
    events: Vec<Event>,
    honk_origins: Vec<HonkOrigin>,
    poses: Vec<Pose>,
    paint_cache: Vec<Option<(CityActorId, [f32; 4])>>,
    retire: Vec<(CityActorId, Recycle)>,
    held_actors: Vec<CityActorId>,
    held_mask: Vec<Option<CityActorId>>,
    life_t: f64,
    spawn_t: f64,
    initial_requested: usize,
    initialized: bool,
    batch: Option<Batch>,
    pending: Option<Pending>,
    wanted: usize,
    fault: Option<NetworkError>,
    steps: u64,
    life_rounds: u64,
    refill_rounds: u64,
}
impl NativeTraffic {
    pub fn new(graph: &DriveGraph, ids: CityIds, limits: Limits) -> Result<Self, NetworkError> {
        if limits.agents == 0
            || limits.agents > 1024
            || limits.circles < 4
            || limits.circles > 8192
            || limits.query_cells == 0
            || limits.query_cells > 4096
            || limits.events < 2 * limits.agents
            || limits.events > 2048
        {
            return Err(NetworkError::Limit("native traffic limits"));
        }
        let mut traffic = Traffic::new(
            graph,
            ids,
            TrafficLimits {
                agents: limits.agents,
                ..Default::default()
            },
        )?;
        traffic.prepare_controller(
            graph,
            ControllerLimits {
                obstacles: limits.circles,
                external_cars: 1,
                emergencies: 0,
                events: limits.events,
                ..Default::default()
            },
        )?;
        Ok(Self {
            traffic,
            limits,
            snapshot: Snapshot::new(limits),
            events: Vec::with_capacity(limits.events),
            honk_origins: Vec::with_capacity(limits.agents),
            poses: Vec::with_capacity(limits.agents),
            paint_cache: vec![None; 1024],
            retire: Vec::with_capacity(limits.agents),
            held_actors: Vec::with_capacity(limits.agents),
            held_mask: vec![None; 1024],
            life_t: 0.,
            spawn_t: 0.,
            initial_requested: 0,
            initialized: false,
            batch: None,
            pending: None,
            wanted: 0,
            fault: None,
            steps: 0,
            life_rounds: 0,
            refill_rounds: 0,
        })
    }
    pub fn agents(&self) -> &[traffic::Agent] {
        self.traffic.agents()
    }
    /// Initialization was attempted successfully, including an interrupted
    /// initial batch. Continue those attempts with step(), not initialize().
    pub fn initialized(&self) -> bool {
        self.initialized
    }
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn honk_origins(&self) -> &[HonkOrigin] {
        &self.honk_origins
    }
    pub fn step_sequence(&self) -> u64 {
        self.steps
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn initialize(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.honk_origins.clear();
        self.check(frame)?;
        if self.initialized {
            return Err(NetworkError::Invalid("native traffic already initialized"));
        }
        if frame.game.paused {
            return Ok(Receipt {
                held: Some(Held::Paused),
                ..Default::default()
            });
        }
        if !foreground_ready(world, frame.game) {
            return Ok(Receipt {
                held: Some(Held::Ground),
                ..Default::default()
            });
        }
        self.events.clear();
        let initial = self.target(
            frame.clock,
            Density {
                country: 1.,
                quiet: false,
                ..frame.density
            },
        )?;
        self.initial_requested = initial;
        self.wanted = initial;
        self.batch = Some(Batch {
            kind: BatchKind::Initial,
            remaining: initial,
        });
        self.initialized = true;
        let result = (|| {
            let mut receipt = Receipt::default();
            self.continue_batch(graph, world, frame, random, ready, &mut receipt)?;
            self.traffic.track_support(world)?;
            self.extract()?;
            Ok(receipt)
        })();
        self.latch(result)
    }
    pub fn step(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.honk_origins.clear();
        self.check(frame)?;
        self.events.clear();
        if !self.initialized {
            return Ok(Receipt {
                held: Some(Held::Uninitialized),
                ..Default::default()
            });
        }
        if frame.game.paused || frame.dt == 0. {
            return Ok(Receipt {
                held: Some(Held::Paused),
                ..Default::default()
            });
        }
        if !foreground_ready(world, frame.game) {
            return Ok(Receipt {
                held: Some(Held::Ground),
                ..Default::default()
            });
        }
        let result = self.advance(graph, world, frame, random, ready);
        self.latch(result)
    }
    fn check(&self, frame: &Frame<'_>) -> Result<(), NetworkError> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        if !frame.dt.is_finite()
            || !(0. ..=0.05).contains(&frame.dt)
            || !frame.clock.is_finite()
            || !(0. ..604800.).contains(&frame.clock)
        {
            return Err(NetworkError::Invalid("native traffic clock"));
        }
        self.target(frame.clock, frame.density)?;
        let _ = frame.profile;
        Ok(())
    }
    fn latch<T>(&mut self, result: Result<T, NetworkError>) -> Result<T, NetworkError> {
        if let Err(error) = result {
            self.fault = Some(error);
        }
        result
    }
    fn target(&self, clock: f64, d: Density) -> Result<usize, NetworkError> {
        if !d.graphics.is_finite()
            || d.graphics < 0.
            || !d.country.is_finite()
            || !(0. ..=1.).contains(&d.country)
        {
            return Err(NetworkError::Invalid("native traffic density"));
        }
        let n = if d.quiet {
            0.
        } else {
            (f64::from(
                traffic::traffic_wanted(clock).ok_or(NetworkError::Invalid("traffic clock"))?,
            ) * d.country
                * d.graphics
                + 0.5)
                .floor()
        };
        if !n.is_finite() || n > self.limits.agents as f64 {
            return Err(NetworkError::Limit("native traffic desired population"));
        }
        Ok(n as usize)
    }
    fn advance(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, NetworkError> {
        self.held_actors.clear();
        self.held_mask.fill(None);
        for a in self.traffic.agents() {
            let id = a.vehicle().id();
            if !traffic_footprint_ready(world, &a.vehicle().car) {
                *self
                    .held_mask
                    .get_mut(id.slot() as usize)
                    .ok_or(NetworkError::Limit("native traffic shared identity slots"))? = Some(id);
                self.held_actors.push(id);
            }
        }
        let mask = &self.held_mask;
        let mut admitted = |a: &traffic::Agent| !held(mask, a.vehicle().id());
        self.traffic.hold_unready(&mut admitted);
        self.traffic.track_support_guarded(world, &mut admitted)?;
        self.snapshot.circles.clear();
        for a in self.traffic.agents() {
            self.snapshot.car(
                &a.vehicle().car,
                CarKey(a.vehicle().id().encoded()),
                a.vehicle().support.height,
                false,
            )?;
        }
        let g = frame.game;
        self.snapshot
            .car(&g.car, CarKey(2), g.car_support.height, g.driving)?;
        if !g.driving {
            self.snapshot.push(Obstacle {
                x: g.walker.x,
                y: g.walker.y,
                z: g.walker
                    .flight
                    .map(|f| f.height)
                    .or(g.walker_support.height),
                r: 0.5,
                vx: g.walker.vx,
                vy: g.walker.vy,
                kind: ObstacleKind::Player,
                car_key: None,
                piece_key: None,
            })?;
        }
        self.snapshot.finish();
        let external = [ExternalCar {
            key: CarKey(2),
            mode: CarMode::Other,
            h: g.car.h,
            length: g.car.dimensions().length,
            working: false,
            bin_round: false,
        }];
        let snapshot = &self.snapshot;
        let mut near = |p, r, out: &mut ObstacleBuffer| snapshot.near(p, r, out);
        let mut inputs = ControllerInputs {
            near: &mut near,
            external_cars: &external,
            emergencies: &[],
            signals: SignalProvider::Absent,
        };
        for a in self.traffic.agents() {
            let v = a.vehicle();
            let c = &v.car;
            if ![c.x, c.y].into_iter().all(f64::is_finite) {
                return Err(NetworkError::Invalid("native honk origin"));
            }
            let class = c
                .four_wheel()
                .ok_or(NetworkError::Invalid("native honk class"))?
                .class;
            self.honk_origins.push(HonkOrigin {
                id: v.id(),
                x: c.x,
                y: c.y,
                class,
            });
        }
        for event in
            self.traffic
                .update_guarded(graph, frame.dt, &mut inputs, random, &mut admitted)?
        {
            self.events.push(Event::Controller(*event));
        }
        self.traffic.track_support_guarded(world, &mut admitted)?;
        self.steps += 1;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        // A resource/readiness-interrupted batch resumes its remaining attempts.
        // Population timers freeze while interrupted; real admitted cars still move.
        if self.batch.is_some() {
            self.continue_batch(graph, world, frame, random, ready, &mut receipt)?;
        } else {
            self.life_t -= frame.dt;
            if self.life_t < 0. {
                self.life_t = 0.5;
                self.life_rounds += 1;
                let [x, y] = actor(g);
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id()) {
                        continue;
                    }
                    let c = &a.vehicle().car;
                    if (a.source_state().jam > 30.
                        || distance(c.x - x, c.y - y) > LIFE_RADIUS * 1.3)
                        && (frame.offscreen)(c.x, c.y)
                    {
                        self.retire.push((a.vehicle().id(), Recycle::JamOrDistance));
                    }
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, &mut receipt)?;
                }
                self.wanted = self.target(frame.clock, frame.density)?;
                let mut surplus = self.agents().len().saturating_sub(self.wanted).min(3);
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id()) {
                        continue;
                    }
                    if surplus == 0 {
                        break;
                    }
                    let c = &a.vehicle().car;
                    if matches!(c.logical_key(), "bus" | "minibus" | "police" | "garbage")
                        || !(frame.offscreen)(c.x, c.y)
                    {
                        continue;
                    }
                    self.retire.push((a.vehicle().id(), Recycle::Surplus));
                    surplus -= 1;
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, &mut receipt)?;
                }
            }
            self.spawn_t -= frame.dt;
            self.wanted = self.target(frame.clock, frame.density)?;
            if self.spawn_t < 0. && self.agents().len() < self.wanted {
                self.spawn_t = 0.25;
                self.refill_rounds += 1;
                self.batch = Some(Batch {
                    kind: BatchKind::Refill,
                    remaining: 10,
                });
                self.continue_batch(graph, world, frame, random, ready, &mut receipt)?;
            }
        }
        let mask = &self.held_mask;
        self.traffic
            .track_support_guarded(world, &mut |a| !held(mask, a.vehicle().id()))?;
        self.extract()?;
        Ok(receipt)
    }
    fn recycle(
        &mut self,
        id: CityActorId,
        reason: Recycle,
        receipt: &mut Receipt,
    ) -> Result<(), NetworkError> {
        self.event(Event::Recycled { actor: id, reason })?;
        drop(
            self.traffic
                .detach(id)
                .ok_or(NetworkError::Invalid("native traffic recycled identity"))?,
        );
        receipt.recycled += 1;
        Ok(())
    }
    fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        if self.events.len() >= self.limits.events {
            return Err(NetworkError::Limit("native traffic frame events"));
        }
        self.events.push(event);
        Ok(())
    }
    fn continue_batch(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
        receipt: &mut Receipt,
    ) -> Result<(), NetworkError> {
        let Some(mut batch) = self.batch.take() else {
            return Ok(());
        };
        let [x, y] = actor(frame.game);
        let mut sampler = None;
        while batch.remaining > 0 {
            if matches!(batch.kind, BatchKind::Refill)
                && self.agents().len() >= self.wanted
                && self.pending.is_none()
            {
                break;
            }
            let candidate = if let Some(pending) = self.pending.take() {
                pending.candidate
            } else {
                if sampler.is_none() {
                    sampler = Some(SpawnSampler::new(
                        graph,
                        frame.edges.load(graph.budget().limits().candidates)?,
                        SpawnKind::Ordinary,
                    )?);
                }
                let mut avoid = |p: [f64; 2], _: &DriveEdge, _| {
                    if matches!(batch.kind, BatchKind::Refill) && !(frame.offscreen)(p[0], p[1]) {
                        return false;
                    }
                    let d = distance(p[0] - x, p[1] - y);
                    d > if matches!(batch.kind, BatchKind::Initial) {
                        25.
                    } else {
                        40.
                    } && d < LIFE_RADIUS
                        // Missing ground is a retained readiness gate below,
                        // never an invented clear cell or a selection reroll.
                        && (!world.ready(p[0], p[1]) || world.base_cell(p[0], p[1]) != 255)
                };
                let Some(candidate) = self.traffic.prepare_candidate(
                    graph,
                    sampler.as_ref().unwrap(),
                    random,
                    &mut avoid,
                )?
                else {
                    batch.remaining -= 1;
                    if matches!(batch.kind, BatchKind::Refill) {
                        break;
                    }
                    continue;
                };
                candidate
            };
            let p = candidate.edge().path().at(candidate.station());
            if !world.ready(p.x, p.y) || world.base_cell(p.x, p.y) == 255 {
                self.pending = Some(Pending {
                    candidate,
                    gate: None,
                });
                self.batch = Some(batch);
                return Ok(());
            }
            match self.traffic.admit(graph, candidate, ready, random)? {
                SpawnOutcome::Spawned(id) => {
                    self.event(Event::Spawned(id))?;
                    receipt.spawned += 1;
                    batch.remaining -= 1;
                }
                SpawnOutcome::Blocked { candidate, gate } => {
                    self.pending = Some(Pending {
                        candidate,
                        gate: Some(gate),
                    });
                    self.batch = Some(batch);
                    return Ok(());
                }
                SpawnOutcome::Empty => {
                    return Err(NetworkError::Invalid("native traffic empty admission"));
                }
            }
        }
        Ok(())
    }
    fn extract(&mut self) -> Result<(), NetworkError> {
        self.poses.clear();
        for a in self.traffic.agents() {
            let v = a.vehicle();
            let c = &v.car;
            let height = v
                .support
                .height
                .filter(|h| h.is_finite())
                .ok_or(NetworkError::Invalid("native traffic support height"))?;
            let class = c
                .four_wheel()
                .ok_or(NetworkError::Invalid("native traffic render class"))?
                .class;
            let cached = self
                .paint_cache
                .get_mut(v.id().slot() as usize)
                .ok_or(NetworkError::Limit("native traffic shared identity slots"))?;
            let color = if let Some((id, color)) = *cached
                && id == v.id()
            {
                color
            } else {
                let color = paint(v.paint())?;
                *cached = Some((v.id(), color));
                color
            };
            self.poses.push(Pose {
                id: v.id(),
                class,
                paint: color,
                x: c.x,
                y: c.y,
                h: c.h,
                height,
                level: v.support.level,
                vx: c.vx,
                vy: c.vy,
                braking: c.braking,
            });
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_actors","missing":["signals","scheduled_buses","city_parked_cars","crowd","trams","responders","furniture"],
            "initialized":self.initialized,"active":self.agents().len(),"wanted":self.wanted,"initial_requested":self.initial_requested,
            "initial_complete":self.initialized && !self.batch.as_ref().is_some_and(|b|matches!(b.kind,BatchKind::Initial)),
            "remaining_attempts":self.batch.as_ref().map(|b|b.remaining),"pending":self.pending.as_ref().map(|p|serde_json::json!({"kind":p.candidate.kind(),"gate":p.gate.map_or("Ground".to_owned(),|g|format!("{g:?}")),"station":p.candidate.station(),"edge":p.candidate.edge().serial()})),
            "life_t":self.life_t,"spawn_t":self.spawn_t,"steps":self.steps,"life_rounds":self.life_rounds,"refill_rounds":self.refill_rounds,
            "held_actors":self.held_actors,"held_count":self.held_actors.len(),"held_reason":(!self.held_actors.is_empty()).then_some("ground readiness"),
            "held_circles":self.snapshot.circles.iter().filter(|c|c.value.car_key.is_some_and(|k|held_key(&self.held_mask,k))).count(),
            "held_snapshot_moving":self.snapshot.circles.iter().filter(|c|c.value.car_key.is_some_and(|k|held_key(&self.held_mask,k))&&(c.value.vx!=0.||c.value.vy!=0.)).count(),
            "circles":self.snapshot.circles.len(),"scratch_bytes":self.snapshot.circles.capacity()*std::mem::size_of::<Circle>()+self.poses.capacity()*std::mem::size_of::<Pose>()+self.events.capacity()*std::mem::size_of::<Event>()+self.retire.capacity()*std::mem::size_of::<(CityActorId,Recycle)>()+self.paint_cache.capacity()*std::mem::size_of::<Option<(CityActorId,[f32;4])>>()+self.held_actors.capacity()*std::mem::size_of::<CityActorId>()+self.held_mask.capacity()*std::mem::size_of::<Option<CityActorId>>()+self.honk_origins.capacity()*std::mem::size_of::<HonkOrigin>(),
            "fault":self.fault.map(|e|format!("{e:?}"))})
    }
}
fn held(mask: &[Option<CityActorId>], id: CityActorId) -> bool {
    mask.get(id.slot() as usize) == Some(&Some(id))
}
fn held_key(mask: &[Option<CityActorId>], key: CarKey) -> bool {
    (key.0 as u32)
        .checked_sub(3)
        .and_then(|slot| mask.get(slot as usize))
        .is_some_and(|id| id.is_some_and(|id| id.encoded() == key.0))
}
fn traffic_footprint_ready(world: &impl Ground, car: &Car) -> bool {
    if !world.ready(car.x, car.y) {
        return false;
    }
    for dx in [-8., 0., 8.] {
        for dy in [-8., 0., 8.] {
            if (dx != 0. || dy != 0.) && !world.ready(car.x + dx, car.y + dy) {
                return false;
            }
        }
    }
    true
}
fn actor(g: &Game) -> [f64; 2] {
    if g.driving {
        [g.car.x, g.car.y]
    } else {
        [g.walker.x, g.walker.y]
    }
}
fn foreground_ready(w: &impl Ground, g: &Game) -> bool {
    w.ready(g.car.x, g.car.y) && (g.driving || w.ready(g.walker.x, g.walker.y))
}
fn paint(s: &str) -> Result<[f32; 4], NetworkError> {
    let color = sop_render::hatch::HatchAppearance::from_hex(s, 0)
        .map_err(|_| NetworkError::Invalid("native traffic paint"))?
        .linear;
    Ok([color[0], color[1], color[2], 1.])
}
