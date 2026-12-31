//! Source ordinary Crowd controller. External tours, passengers, injuries and
//! car/person capsule contacts are deliberately separate producers.
use crate::{
    city_identity::{ActorLease, CityActorId, CityIds},
    interaction::distance,
    network::{NetworkError, OwnedAllocation, WalkEdge, WalkGraph, clamp},
    player::{AnimationState, Clip, jump_height},
    support::Support,
};
use std::{cell::Cell, collections::BTreeMap, sync::Arc};
pub mod population;
mod population_topology;
pub use population_topology::PopulationTopology;
mod avoidance;
mod trams;
mod track;
mod arrival;
mod ejection;
mod spawn_cursor;
pub use spawn_cursor::{ScatterBatch, SpawnAtCursor, SpawnProgress};
mod passenger;
mod paths;
mod journeys;
mod rider_preflight;
mod waiting;
pub mod tours;
pub use waiting::{Hold, HoldKey};
pub use rider_preflight::SpawnRegionReceipt;
pub use passenger::ParkedPerson;
pub type Error = NetworkError;
// Source's largest constructor room plus its sixteen callback pictures.
// Hosts select query-relevant rigid contacts independently of this roster.
const MAX_PEOPLE: usize = population::PEOPLE * population::MAX_FACTOR + population::EXTRA_PICTURES;
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub people: usize,
    pub edges: usize,
    pub segments: usize,
    pub stations: usize,
    pub cache_bytes: usize,
    pub work: usize,
}
impl Limits {
    /// Streamed Worlds and metadata share the WalkGraph. Use its finite
    /// production ceilings while charging only the actual resident index.
    pub fn streamed(graph: &WalkGraph, people: usize) -> Self {
        let limits = graph.budget().limits();
        let ceiling = crate::network::GraphLimits::default();
        Self {
            people,
            edges: limits.edges.min(ceiling.edges),
            segments: limits.points.min(ceiling.points),
            ..Self::default()
        }
    }
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            people: 1,
            edges: 8192,
            segments: 65_536,
            stations: 4096,
            cache_bytes: 16 * 1024 * 1024,
            work: 100_000,
        }
    }
}
/// Source callbacks. `None` road means the actual absent optional callback;
/// missing required data is Err, never a known-clear sample. NativeKnown may
/// explicitly supply its existing collision policy without source-grid claims.
/// Source Footfall.pull at a walking edge midpoint, borrowed only for this step.
pub type TurnPull<'a> = dyn Fn(&WalkEdge) -> Result<f64, Error> + 'a;
pub type RailBodyVisitor<'a> = dyn FnMut(&[crate::trams::Part; 3], &[Option<f64>; 3]) + 'a;
pub trait Environment {
    /// Static track geometry is available even between tram services.
    fn tram_track(&self, _x: f64, _y: f64, _level: i32) -> Option<crate::play::TramTrack> { None }
    /// Local bodies used for pedestrian contact, in tail-to-nose order.
    fn rail_bodies(&self, _visit: &mut RailBodyVisitor<'_>) {}
    /// Points on the actual rail path at 1, 4.5, 8 and 11.5 m from the nose.
    fn rail_paths(&self, _visit:&mut dyn FnMut([crate::trams::Part;4],f64)) {}
    /// The stationary driver's active close warning and open strokes.
    fn rail_doors(&self) -> Option<([crate::trams::Part; 6], u8)> { None }
    fn rail_level(&self, _x:f64, _y:f64) -> Option<i32> { None }
    fn signals(&self) -> Option<(&crate::signals::Catalogue, f64)> { None }
    fn cell(&self, x: f64, y: f64) -> Result<u8, Error>;
    fn fence(&self, x: f64, y: f64, radius: f64, up: f64) -> Result<bool, Error>;
    fn road(&self, x: f64, y: f64) -> Result<Option<bool>, Error>;
    /// Frozen source circle positions/order, with CURRENT car velocities.
    fn obstacles(
        &self,
        x: f64,
        y: f64,
        radius: f64,
        visit: &mut dyn FnMut(Obstruction),
    ) -> Result<(), Error>;
}
#[derive(Clone, Copy, Debug)]
pub struct Obstruction {
    pub x: f64,
    pub y: f64,
    pub height: Option<f64>,
    pub radius: f64,
    pub vx: f64,
    pub vy: f64,
    pub kind: ObstructionKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObstructionKind {
    Car,
    Piece,
    Tram,
    Other,
}
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}
impl Threat {
    fn scan(&self) -> Option<[f64;4]> {
        let speed=distance(self.vx,self.vy);
        if speed<1.5 { return None; }
        Some([self.vx/speed,self.vy/speed,(9.+speed*1.1).powi(2),(3.+speed*0.35).powi(2)])
    }
}
#[derive(Clone, Copy, Debug)]
pub struct PlayerFoot {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Wardrobe {
    pub cold: f64,
    pub warm: f64,
}
impl Default for Wardrobe {
    fn default() -> Self {
        Self {
            cold: 0.,
            warm: 0.4,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub hex: [u32; 4],
    pub sleeves: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Appearance {
    pub group: usize,
    pub person: usize,
    pub choice: usize,
    pub look: Look,
}
#[derive(Clone, Debug)]
pub struct Spot {
    pub edge: Arc<WalkEdge>,
    pub station: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Walk,
    Flee,
    Down,
    Rejoin,
    Hold,
}
#[derive(Clone, Debug)]
pub struct Person {
    pub edge: Arc<WalkEdge>,
    pub station: f64,
    pub forward: bool,
    pub side: f64,
    pub lane: f64,
    pub speed: f64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub vx: f64,
    pub vy: f64,
    pub state: State,
    pub time: f64,
    pub pause: f64,
    pub z: f64,
    pub animation: AnimationState,
    pub appearance: Appearance,
    pub dodge: f64,
    pub dodge_to: f64,
    pub pace: f64,
    pub cap: f64,
    pub stuck: f64,
    pub serial: u64,
    pub support: Support,
    /// Actual source knocked-down recovery and post-getup escape intent.
    pub then: Option<[f64; 2]>,
    pub hurt: Option<f64>,
    pub grave: bool,
    pub rider_seed: Option<u64>,
    /// Source tours guide protection; hold remains a distinct Source state.
    pub kept: bool,
    journey: journeys::Journey,
    target: Option<Spot>,
    pub hold: Option<Hold>,
}
/// Checked against the same full-ID owner before using a solved old-pose contact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct PoseRevision(u64);
pub struct Civilian {
    revision: PoseRevision,
    lease: ActorLease,
    data: Person,
}
impl Civilian {
    pub fn pose_revision(&self)->PoseRevision { self.revision }
    pub fn id(&self) -> CityActorId {
        self.lease.id()
    }
    pub fn person(&self) -> &Person {
        &self.data
    }
    pub fn support_mut(&mut self) -> &mut Support {
        &mut self.data.support
    }
}
struct Sides {
    at: f64,
    wall: Vec<f32>,
    kerb: Vec<f32>,
    from: Vec<f32>,
    inside: f64,
    _allocation: OwnedAllocation,
}
impl Sides {
    fn fresh(&self, clock: f64) -> bool {
        clock - self.at < 60.
    }

    fn indoor(&self) -> bool {
        self.inside > 0.3
    }
}
// Sorted by cell then original graph/point ordinal. Geometry remains in the
// existing indexed Arc owner. Two u32 ordinals fit the original 24 bytes.
struct IndexedSegment {
    cell: [i32; 2],
    start: f64,
    // The pair is the original insertion order, including equal-cell ties.
    edge: u32,
    point: u32,
}
const _: () = assert!(std::mem::size_of::<IndexedSegment>() == 24);
struct Segment<'a> {
    edge: &'a Arc<WalkEdge>,
    a: [f64; 2],
    b: [f64; 2],
    start: f64,
}
#[derive(Clone, Copy, Default)]
struct Room {
    lo: f64,
    hi: f64,
    pave: bool,
    sign: f64,
}
#[derive(Clone, Copy, Default)]
struct Way {
    now: f64,
    ahead: f64,
    room: Room,
    bx: f64,
    by: f64,
    ux: f64,
    uy: f64,
    nx: f64,
    ny: f64,
}
// Lazy street surveys are bounded separately from the actor loop. Each
// station still costs one dispatch and every point callback is metered.
// Constructors, preflights and other caller-supplied budgets stay scalar.
struct Survey {
    remaining: Cell<usize>,
    probes: Cell<usize>,
    batch_limit: usize,
}

struct Queries<'a> {
    survey: Option<Survey>,
    env: &'a dyn Environment,
    left: Cell<usize>,
    fault: Cell<Option<Error>>,
}
impl<'a> Queries<'a> {
    fn new(env: &'a dyn Environment, work: usize) -> Self {
        Self {
            env,
            survey: None,
            left: Cell::new(work),
            fault: Cell::new(None),
        }
    }
    fn live(env: &'a dyn Environment, limits: Limits) -> Self {
        Self {
            survey: Some(Survey {
                remaining: Cell::new(limits.stations),
                probes: Cell::new(0),
                batch_limit: limits.work,
            }),
            ..Self::new(env, limits.work)
        }
    }
    fn spent(&self, allowance: usize) -> usize {
        allowance - self.left.get() + self.survey.as_ref().map_or(0, |s| s.probes.get())
    }
    fn charge(&self) -> bool {
        self.charge_many(1)
    }
    fn charge_many(&self, count: usize) -> bool {
        if self.fault.get().is_some() {
            return false;
        }
        let Some(remaining) = self.left.get().checked_sub(count) else {
            self.left.set(0);
            self.fault.set(Some(Error::Limit("crowd step work")));
            return false;
        };
        self.left.set(remaining);
        true
    }
    fn get<T>(&self, fallback: T, f: impl FnOnce() -> Result<T, Error>) -> T {
        if !self.charge() {
            return fallback;
        }
        match f() {
            Ok(v) => v,
            Err(e) => {
                self.fault.set(Some(e));
                fallback
            }
        }
    }
    fn cell(&self, x: f64, y: f64) -> u8 {
        self.get(255, || self.env.cell(x, y))
    }
    fn fence(&self, x: f64, y: f64, r: f64, z: f64) -> bool {
        self.get(true, || self.env.fence(x, y, r, z))
    }
    fn road(&self, x: f64, y: f64) -> Option<bool> {
        self.get(None, || self.env.road(x, y))
    }
    fn blocked(&self, x: f64, y: f64, z: f64) -> bool {
        self.cell(x, y) != 0 || self.fence(x, y, 0.15, z)
    }
    fn random(&self, r: &mut dyn FnMut() -> f64) -> f64 {
        self.get(0., || {
            let v = r();
            if v.is_finite() && (0. ..1.).contains(&v) {
                Ok(v)
            } else {
                Err(Error::Invalid("crowd random"))
            }
        })
    }
}
#[derive(Default, serde::Serialize)]
pub struct WalkingStats {
    pub planned_turns: u64,
    pub keep_right: u64,
    pub red_wait_steps: u64,
    pub green_checks: u64,
    pub goals: u64,
    pub arrivals: u64,
    pub goal_turns: u64,
    pub shortcuts: u64,
    pub midblock: u64,
    pub midblock_completed: u64,
    pub detours: u64,
    pub traffic_waits: u64,
    pub rail_clearance_steps: u64,
    pub narrow_waits: u64,
}
pub struct Crowd {
    destinations: journeys::Destinations,
    walking: WalkingStats,
    hold_scope:usize,
    hold_generation:u64,
    people: Vec<Civilian>,
    pending: Option<Person>,
    pending_spawn: Option<ejection::SpawnAt>,
    pending_reuse: Option<(CityActorId,PoseRevision)>,
    source_room: Option<usize>,
    pending_owner: Arc<std::sync::atomic::AtomicBool>,
    serial: u64,
    limits: Limits,
    sides: BTreeMap<u64, Sides>,
    segments: Vec<IndexedSegment>,
    indexed: Vec<Arc<WalkEdge>>,
    // Sequential running length through each indexed edge, and Source's
    // anywhere() total in its own summation order; same lease as `indexed`.
    reach: Vec<f64>,
    total_length: f64,
    turn_opts: Vec<(u32,f64)>,
    index_allocation: Option<OwnedAllocation>,
    _allocation: OwnedAllocation,
    graph_budget: crate::network::GraphBudget,
    graph_anchor: Option<Arc<WalkEdge>>,
    cache_bytes: usize,
    clock: f64,
    budget: i32,
    tick: usize,
    room: Room,
    way: Way,
    heads: [i32; 4096],
    links: Vec<i32>,
    spans: [[f64; 4]; 48],
    span_n: usize,
    fault: Option<Error>,
    last_work: usize,
}
impl Crowd {
    pub fn new(graph: &WalkGraph, limits: Limits) -> Result<Self, Error> {
        if limits.people == 0
            || limits.people > MAX_PEOPLE
            || limits.edges > crate::network::GraphLimits::default().edges
            || limits.segments > crate::network::GraphLimits::default().points
            || limits.stations < 2
            || limits.stations > 4096
            || limits.cache_bytes > 16 * 1024 * 1024
            || limits.work > 100_000
        {
            return Err(Error::Limit("crowd limits"));
        }
        let allocation = graph.budget().reserve_owned(0, Self::roster_bytes(limits))?;
        let mut people = Vec::new();
        people
            .try_reserve_exact(limits.people)
            .map_err(|_| Error::Limit("crowd people allocation"))?;
        let mut links = Vec::new();
        links.try_reserve_exact(limits.people)
            .map_err(|_| Error::Limit("crowd links allocation"))?;
        links.resize(limits.people, -1);
        let mut turn_opts = Vec::new();
        turn_opts
            .try_reserve_exact(limits.edges)
            .map_err(|_| Error::Limit("crowd turn allocation"))?;
        if turn_opts.capacity() > limits.edges {
            return Err(Error::Limit("crowd turn capacity"));
        }
        let mut out = Self {
            destinations: Default::default(),
            walking: WalkingStats::default(),
            hold_scope:waiting::new_scope()?,hold_generation:0,
            people,
            pending: None,
            pending_spawn: None,
            pending_reuse: None,
            source_room: None,
            pending_owner: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            serial: 0,
            limits,
            sides: BTreeMap::new(),
            segments: Vec::new(),
            indexed: Vec::new(),
            reach: Vec::new(),
            total_length: 0.,
            turn_opts,
            index_allocation: None,
            _allocation: allocation,
            graph_budget: graph.budget().clone(),
            graph_anchor: graph.edges().first().cloned(),
            cache_bytes: 0,
            clock: 0.,
            budget: 0,
            tick: 0,
            room: Room::default(),
            way: Way::default(),
            heads: [-1; 4096],
            links,
            spans: [[0.; 4]; 48],
            span_n: 0,
            fault: None,
            last_work: 0,
        };
        out.sync_graph(graph)?;
        Ok(out)
    }
    pub fn people(&self) -> &[Civilian] {
        &self.people
    }
    /// Full fixed-capacity owner, including pending person staging and path
    /// choices in Self. Paths/sides/index and escaping cursors charge separately.
    fn roster_bytes(limits: Limits) -> usize {
        std::mem::size_of::<Self>()
            + limits.people * (std::mem::size_of::<Civilian>() + std::mem::size_of::<i32>())
            + limits.edges * std::mem::size_of::<(u32,f64)>()
            + 64
    }
    /// Simulation time keeps glance intervals independent of camera and frame rate.
    pub fn walking_time(&self) -> f64 { self.clock }
}
impl Person {
    pub fn texting(&self, clock: f64) -> Option<bool> {
        let p = self;
        if p.state == State::Hold && let Some(h) = p.hold.filter(|h| h.key == HoldKey::ORDINARY) {
            return Some(p.pace < 0.1 && (p.x-h.x).hypot(p.y-h.y) < 0.5
                && phone_interval(h.serial, clock, true));
        }
        if p.state == State::Walk && !p.kept && p.pace > 0.3 {
            return Some(p.edge.raw().hw != "steps"
                && !p.journey.crossing()
                && phone_interval(p.serial, clock, false));
        }
        None
    }
}
impl Crowd {
    pub fn walking_stats(&self) -> &WalkingStats { &self.walking }
    pub fn capacity(&self) -> usize {
        self.limits.people
    }
    pub fn people_mut(&mut self) -> &mut [Civilian] {
        &mut self.people
    }
    /// Actual Crowd.leap mutation. z is deliberately left until animate next
    /// step; a leap is neither a fabricated injury nor a downward knock.
    pub fn leap(
        &mut self,
        id: CityActorId,
        normal: [f64; 2],
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !normal.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("crowd leap normal"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd leap actor"))?
            .data;
        let r = random();
        if !r.is_finite() || !(0. ..1.).contains(&r) {
            self.fault = Some(Error::Invalid("crowd leap random"));
            return Err(self.fault.unwrap());
        }
        p.state = State::Flee;
        p.time = 1. + r * 0.8;
        p.vx = normal[0] * 6.;
        p.vy = normal[1] * 6.;
        p.then = None;
        if p.animation.name != Clip::Jump || p.animation.done() {
            p.animation.play(Clip::Jump, true, 0.08)
        }
        Ok(())
    }
    /// Source bump's final grid-admitted position write; support is refreshed
    /// by its actual owner after the complete ordered contact pass.
    pub fn push_contact(&mut self, id: CityActorId, point: [f64; 2]) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !point.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("crowd contact point"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd contact actor"))?
            .data;
        [p.x, p.y] = point;
        Ok(())
    }
    pub fn pending(&self) -> Option<&Person> {
        self.pending.as_ref()
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn last_work(&self) -> usize {
        self.last_work
    }
    pub fn retained_bytes(&self) -> usize {
        Self::roster_bytes(self.limits)
            + self.cache_bytes
            + self.indexed.capacity() * std::mem::size_of::<Arc<WalkEdge>>()
            + self.reach.capacity() * std::mem::size_of::<f64>()
            + self.segments.capacity() * std::mem::size_of::<IndexedSegment>()
            + 256
    }
    pub fn retire(&mut self, id: CityActorId) -> bool {
        if let Some(i) = self.people.iter().position(|p| p.id() == id) {
            self.people.swap_remove(i);
            true
        } else {
            false
        }
    }
    /// Exact explicit-spot Crowd.add RNG/Look and placement. One retained candidate
    /// survives missing authored assets; repeated prepare cannot reroll it.
    pub fn prepare_at(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        spot: Spot,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<&Person, Error> {
        if self.pending_spawn.is_some() {
            return Err(Error::Invalid("pending source spawnAt"));
        }
        self.prepare_at_budget(graph, env, spot, wardrobe, r, self.limits.work)
    }
    fn prepare_at_budget(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        spot: Spot,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
        work: usize,
    ) -> Result<&Person, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() {
            return self
                .pending
                .as_ref()
                .ok_or(Error::Invalid("crowd candidate"));
        }
        if self.people.len() == self.limits.people {
            return Err(Error::Limit("crowd cohort full"));
        }
        if !graph.owns_edge(&spot.edge)
            || !spot.station.is_finite()
            || spot.station < 0.
            || spot.station > spot.edge.path().length()
            || ![wardrobe.cold, wardrobe.warm]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        {
            return Err(Error::Invalid("crowd explicit spot/wardrobe"));
        }
        let serial = self.serial;
        let next = serial.checked_add(1).ok_or(Error::Limit("crowd serial"))?;
        let q = Queries::new(env, work);
        let mut p = self.construct_person(spot, wardrobe, &q, r)?;
        self.place(graph, &q, &mut p, r);
        self.last_work = work - q.left.get();
        if let Some(e) = q.fault.get() {
            self.fault = Some(e);
            return Err(e);
        }
        self.serial = next;
        self.pending = Some(p);
        Ok(self.pending.as_ref().unwrap())
    }
    fn construct_person(&self, spot:Spot, wardrobe:Wardrobe, q:&Queries<'_>, r:&mut dyn FnMut()->f64) -> Result<Person,Error> {
        let serial=self.serial;
        let forward = q.random(r) > 0.5;
        let side = if q.random(r) > 0.5 { 1. } else { -1. };
        let lane = q.random(r);
        let speed = 1.1 + q.random(r) * 0.6;
        let animation = AnimationState {
            name: Clip::Walk,
            t: q.random(r) * 2.,
            ..Default::default()
        };
        let animation = AnimationState {
            phase: (animation.t / Clip::Walk.duration()) % 1.,
            ..animation
        };
        let look = random_look(q, r, wardrobe);
        let person =
            usize::try_from(serial).map_err(|_| Error::Limit("crowd appearance ordinal"))?;
        let choice = (7919u64
            .checked_add(
                serial
                    .checked_mul(104729)
                    .ok_or(Error::Limit("avatar ordinal"))?,
            )
            .ok_or(Error::Limit("avatar ordinal"))?
            % 14) as usize;
        let p = Person {
            edge: spot.edge,
            station: spot.station,
            forward,
            side,
            lane,
            speed,
            x: 0.,
            y: 0.,
            heading: 0.,
            vx: 0.,
            vy: 0.,
            state: State::Walk,
            time: 0.,
            pause: 0.,
            z: 0.,
            animation,
            appearance: Appearance {
                group: 1,
                person,
                choice,
                look,
            },
            dodge: 0.,
            dodge_to: 0.,
            pace: 0.,
            cap: f64::INFINITY,
            stuck: 0.,
            serial,
            support: Support::default(),
            then: None,
            hurt: None,
            grave: false,
            rider_seed: None,
            kept: false,
            journey: Default::default(),
            target: None,
            hold: None,
        };
        Ok(p)
    }
    /// Readiness callback must identify the exact candidate's actual authored
    /// model + Look. False retains it and consumes neither a lease nor RNG.
    pub fn admit(
        &mut self,
        ids: &CityIds,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, Error> {
        self.admit_inner(ids, None, ready)
    }
    pub fn admit_with_capacity(
        &mut self,
        ids: &CityIds,
        capacity: &mut crate::city_identity::ActorCapacity,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, Error> {
        self.admit_inner(ids, Some(capacity), ready)
    }
    fn admit_inner(
        &mut self,
        ids: &CityIds,
        capacity: Option<&mut crate::city_identity::ActorCapacity>,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let Some(p) = &self.pending else {
            return Ok(None);
        };
        if !ready(p) {
            return Ok(None);
        }
        if self.pending_reuse.is_some(){ return self.admit_reused(ids); }
        let lease = if let Some(capacity) = capacity {
            ids.allocate_reserved(capacity)?
        } else {
            ids.allocate()?
        };
        let id = lease.id();
        self.pending_spawn = None;
        self.people.push(Civilian {
            revision:PoseRevision::default(),
            lease,
            data: self.pending.take().unwrap(),
        });
        Ok(Some(id))
    }
    /// Source Traffic sees PRE-Crowd positions. No pavement-driver extension is
    /// invented here; host may separately include the actual pavementNear branch.
    pub fn traffic_people(
        &self,
        visit: &mut dyn FnMut(CityActorId, f64, f64, Option<f64>, f64, f64),
    ) {
        for a in &self.people {
            let p = &a.data;
            if p.state != State::Walk || p.edge.side() == 0. {
                visit(a.id(), p.x, p.y, p.support.height, p.vx, p.vy)
            }
        }
    }
    #[allow(clippy::too_many_arguments)] // Explicit source callbacks and host readiness are independent.
    pub fn update(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        dt: f64,
        threats: &[Threat],
        player: Option<PlayerFoot>,
        figure_size: f64,
        r: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut(&Civilian) -> bool,
        seen: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<(), Error> {
        self.update_with_tours(graph,None,env,dt,threats,player,figure_size,r,ready,seen,None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_tours(&mut self,graph:&WalkGraph,pull:Option<&TurnPull<'_>>,env:&dyn Environment,dt:f64,threats:&[Threat],player:Option<PlayerFoot>,figure_size:f64,r:&mut dyn FnMut()->f64,ready:&mut dyn FnMut(&Civilian)->bool,seen:&mut dyn FnMut(f64,f64)->bool,mut tours:Option<&mut tours::Tours>)->Result<(),Error>{
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !dt.is_finite()
            || !(0. ..=0.1).contains(&dt)
            || !figure_size.is_finite()
            || figure_size <= 0.
            || threats.len() > 1025
        {
            return Err(Error::Invalid("crowd frame"));
        }
        if threats
            .iter()
            .any(|v| ![v.x, v.y, v.vx, v.vy].into_iter().all(f64::is_finite))
        {
            return Err(Error::Invalid("crowd threat"));
        }
        // Source people.ts prepares the immutable direction and both radii
        // once. Retain the scalar tail and every original per-person charge.
        let mut scan = [None; 128];
        for (out, c) in scan.iter_mut().zip(threats) {
            *out = c.scan();
        }
        let q = Queries::live(env, self.limits);
        let tracks = trams::Approaches::new(&q)?;
        self.tick = (self.tick + 1) % 4;
        self.clock += dt;
        self.budget = 6;
        self.heads.fill(-1);
        for (i, p) in self.people.iter().enumerate() {
            let b = bucket(p.data.x, p.data.y);
            self.links[i] = self.heads[b];
            self.heads[b] = i as i32;
        }
        for i in 0..self.people.len() {
            if !ready(&self.people[i]) {
                continue;
            }
            let mut p = self.people[i].data.clone();
            let mut revision=self.people[i].revision;
            p.time -= dt;
            if p.hurt.is_some() {
                if p.state != State::Down {
                    ejection::revive(&mut p);
                } else {
                    let hurt = p.hurt.as_mut().unwrap();
                    *hurt += dt;
                    if *hurt > 240. {
                        ejection::revive(&mut p);
                    } else {
                        p.time = 5.;
                    }
                }
            }
            if matches!(p.state, State::Walk | State::Hold) {
                for (index, c) in threats.iter().enumerate() {
                    if !q.charge() {
                        break;
                    }
                    let Some([ux,uy,reach2,jump2]) = scan.get(index).copied().unwrap_or_else(|| c.scan()) else {
                        continue;
                    };
                    let dx = p.x - c.x;
                    let dy = p.y - c.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 > reach2 {
                        continue;
                    }
                    let side = dx * uy - dy * ux;
                    if dx * ux + dy * uy > -1. && side.abs() < 4. {
                        let sign = if side >= 0. { 1. } else { -1. };
                        p.state = State::Flee;
                        p.time = 1. + q.random(r) * 0.8;
                        p.vx = uy * sign * 5.5;
                        p.vy = -ux * sign * 5.5;
                        if d2 < jump2 {
                            p.animation.play(Clip::Jump, true, 0.08)
                        }
                        break;
                    }
                }
            }
            let independent = p.state == State::Walk && !p.kept
                && !tours.as_deref().is_some_and(|t| t.grouped(self.people[i].id(), p.serial));
            if !independent { p.journey = Default::default(); }
            if independent && tracks.make_way(&q,&mut p,dt) {
                // A red light can keep the original journey at its gate.
                // Resume that same journey when the tram has gone past.
                self.walking.rail_clearance_steps+=1;
            } else if p.state == State::Walk {
                let mut red = false;
                let local = independent && p.pause <= 0. && self.local_step(&q, &mut p, dt);
                if p.pause > 0. {
                    p.pause -= dt
                } else if !local {
                    red = self.wait_at_crossing(&q, &mut p);
                    if !red && p.stuck < 0.3 {
                        p.station += if p.forward { 1. } else { -1. } * p.speed.min(p.cap) * dt;
                    }
                    if p.station < 0. || p.station > p.edge.path().length() {
                        if !tours.as_deref_mut().is_some_and(|t|t.turn(self.people[i].id(),&mut p)) {
                            self.turn(graph, &q, &mut p, r, pull)
                        }
                        red = self.wait_at_crossing(&q, &mut p);
                    }
                    if !red && q.random(r) < dt * 0.02 {
                        p.pause = 1. + q.random(r) * 4.;
                    }
                }
                let queued = !red && !local && independent && self.held_inside_crossing(&q, &p);
                if !red && !queued {
                    p.journey.wait = Default::default();
                }
                if red {
                    p.pace = 0.;
                    if p.journey.gate > 0. {
                        self.make_room(&q, &mut p, dt);
                    } else if independent {
                        self.wait_clear_of_lane(&q, &mut p, dt, false);
                    }
                    p.stuck = 0.;
                    p.cap = f64::INFINITY;
                } else if queued && self.wait_clear_of_lane(&q, &mut p, dt, true) {
                    p.stuck = 0.;
                } else if !local {
                    if i % 4 == self.tick {
                        if self.indoor(&q, &p.edge, false) {
                            self.place(graph, &q, &mut p, r)
                        }
                        self.avoid(&q, &mut p, i, player, tours.as_deref(), independent);
                    }
                    self.follow(&q, &mut p, dt);
                }
                self.cross_tracks(&q, &self.people[i].data, &mut p, red, dt);
                if p.stuck > 1.5 {
                    let routed=tours.as_deref().is_some_and(|t|t.has_route(self.people[i].id(),p.serial));
                    let candidate = if seen(p.x, p.y)||routed {
                        None
                    } else {
                        Some(self.spot(&q, &mut p, 0.))
                    };
                    if let Some((x, y, _)) = candidate.filter(|&(x, y, _)| {
                        !q.blocked(x, y, 0.) && distance(x - p.x, y - p.y) > 0.3
                    }) {
                        let _ = (x, y);
                        self.place(graph, &q, &mut p, r)
                    } else if routed {
                        let before=[p.x,p.y];
                        self.past_corner(&q,&mut p,r);
                        if [p.x,p.y]!=before {
                            let a=&self.people[i];
                            p.support=tours.as_deref().and_then(|t|t.corner_floor(a.id(),revision,&p)).ok_or(Error::Invalid("Source tour corner preflight changed"))?;
                            revision=PoseRevision(revision.0.checked_add(1).ok_or(Error::Limit("Source tour corner revision"))?);
                        }
                    } else {
                        p.forward = !p.forward;
                        p.stuck = 0.;
                        p.dodge = 0.;
                        p.dodge_to = 0.;
                    }
                }
            } else if p.state == State::Hold {
                Self::to_hold(&q, &mut p, dt);
            } else {
                if p.state == State::Down {
                    let k = (-4. * dt).exp();
                    p.vx *= k;
                    p.vy *= k;
                }
                if p.state == State::Rejoin
                    && let Some(t) = &p.target
                {
                    let target = t.edge.path().at(t.station);
                    let dx = target.x - p.x;
                    let dy = target.y - p.y;
                    let d = distance(dx, dy);
                    if d < 0.4 || p.time < -8. {
                        p.state = State::Walk;
                        p.edge = t.edge.clone();
                        p.station = t.station;
                        p.stuck = 0.;
                        p.cap = f64::INFINITY
                    } else {
                        p.vx = dx / d * 1.8;
                        p.vy = dy / d * 1.8
                    }
                }
                let nx = p.x + p.vx * dt;
                let ny = p.y + p.vy * dt;
                let in_wall = q.blocked(p.x, p.y, p.z);
                if in_wall || !q.blocked(nx, p.y, p.z) {
                    p.x = nx
                } else {
                    p.vx *= -0.3
                }
                if in_wall || !q.blocked(p.x, ny, p.z) {
                    p.y = ny
                } else {
                    p.vy *= -0.3
                }
                if p.state != State::Down && distance(p.vx, p.vy) > 0.3 {
                    p.heading = p.vy.atan2(p.vx)
                }
                if p.time < 0. && p.state == State::Down && p.then.is_some() {
                    let [vx, vy] = p.then.take().unwrap();
                    p.state = State::Flee;
                    p.time = 2.5;
                    p.vx = vx;
                    p.vy = vy;
                } else if p.time < 0. && matches!(p.state, State::Flee | State::Down) {
                    if let Some(target) = self.nearest_inner(&q, p.x, p.y) {
                        p.target = Some(target);
                        p.state = State::Rejoin;
                        p.time = 0.
                    } else {
                        p.state = State::Walk
                    }
                }
            }
            if seen(p.x, p.y) {
                if p.state == State::Down {
                    if p.time < 1.25 {
                        p.animation.play(Clip::Getup, false, 0.1);
                    }
                    p.animation.step(dt, 1.);
                } else if p.animation.name == Clip::Jump && !p.animation.done() {
                    p.animation.step(dt, 1.)
                } else {
                    let pace = if matches!(p.state, State::Walk | State::Hold) {
                        p.pace
                    } else {
                        distance(p.vx, p.vy)
                    };
                    p.animation.locomote(dt, pace, figure_size)
                }
                p.z = if p.animation.name == Clip::Jump {
                    jump_height(p.animation.t, 0.7)
                } else {
                    0.
                };
            }
            if let Some(e) = q.fault.get() {
                self.fault = Some(e);
                self.last_work = q.spent(self.limits.work);
                return Err(e);
            }
            self.people[i].data = p;
            self.people[i].revision=revision;
        }
        self.last_work = q.spent(self.limits.work);
        Ok(())
    }
}
fn bucket(x: f64, y: f64) -> usize {
    bucket_cell((x / 3.).floor() as i32, (y / 3.).floor() as i32)
}
fn phone_interval(serial: u64, clock: f64, waiting: bool) -> bool {
    // Spread glances across people without consuming the simulation RNG.
    let phase = serial.wrapping_mul(0x9e3779b97f4a7c15) as f64 / u64::MAX as f64;
    let (period, duration) = if waiting {
        (30., 24.)
    } else {
        (44. + (serial % 29) as f64, 3. + (serial % 4) as f64)
    };
    (clock + phase * period) % period < duration
}

fn bucket_cell(i: i32, j: i32) -> usize {
    ((i.wrapping_mul(73856093) ^ j.wrapping_mul(19349663)) & 4095) as usize
}
fn random_look(q: &Queries<'_>, r: &mut dyn FnMut() -> f64, w: Wardrobe) -> Look {
    look_from_samples(std::array::from_fn(|_| q.random(r)), w)
}
/// The actual source randomLook mapping, shared by civilian and rider
/// constructors. The caller owns validation, query accounting and draw order.
pub fn look_from_samples(draws: [f64; 5], w: Wardrobe) -> Look {
    const SHIRTS: [u32; 15] = [
        0x3b4a63, 0x5c3a3a, 0x2f2f33, 0x6a6f5a, 0x8a6d4e, 0xa8a39a, 0x264653, 0x7b4b6a, 0xc26a3d,
        0x4f6d7a, 0x1f2a36, 0x9c3b30, 0xd8d2c4, 0xb8893a, 0xe0e0dc,
    ];
    const COATS: [u32; 15] = [
        0x1f2329, 0x1f2329, 0x232c3d, 0x232c3d, 0x33363b, 0x3a3f35, 0x4b3b2e, 0x8c6f4d, 0x5a2a2e,
        0x6d7074, 0x2c4a52, 0xa3352c, 0xc08a2a, 0xd6d1c6, 0x2f5b6e,
    ];
    const PANTS: [u32; 8] = [
        0x23272e, 0x2f3a4f, 0x3e3a33, 0x5a5347, 0x1b1b1d, 0x44506a, 0x6b6255, 0x2b3b36,
    ];
    const SKIN: [u32; 5] = [0xe3b99a, 0xd4a383, 0xb9825f, 0x8d5a3e, 0xf0cdb3];
    const HAIR: [u32; 7] = [
        0x2a1d15, 0x4a3222, 0x8a6a44, 0x1a1a1a, 0xb9b1a6, 0x6e4a2c, 0xc9a063,
    ];
    let top = draws[0];
    let coat = (top * 89.) % 1. < w.cold;
    let tops = if coat { COATS } else { SHIRTS };
    let hex = [
        tops[(top * 15.).floor() as usize],
        PANTS[(draws[1] * 8.).floor() as usize],
        SKIN[(draws[2] * 5.).floor() as usize],
        HAIR[(draws[3] * 7.).floor() as usize],
    ];
    let bare = draws[4] >= 0.2 + 0.7 * (1. - w.warm) + 0.1 * w.cold;
    Look {
        hex,
        sleeves: coat || !bare,
    }
}

/// Source figures.courierLook: all FIVE original randomLook samples are
/// consumed before the caller's spawnAt constructor, then jacket/pants/sleeves
/// are overridden. It is not a new random stream or a rider appearance claim.
pub fn courier_look(draws: [f64; 5], wardrobe: Wardrobe, colour: u32) -> Result<Look, Error> {
    if draws
        .into_iter()
        .any(|v| !v.is_finite() || !(0. ..1.).contains(&v))
        || [wardrobe.cold, wardrobe.warm]
            .into_iter()
            .any(|v| !v.is_finite() || !(0. ..=1.).contains(&v))
        || colour > 0xffffff
    {
        return Err(Error::Invalid("source courier Look"));
    }
    let mut look = look_from_samples(draws, wardrobe);
    look.hex[0] = colour;
    look.hex[1] = 0x23272e;
    look.sleeves = true;
    Ok(look)
}
