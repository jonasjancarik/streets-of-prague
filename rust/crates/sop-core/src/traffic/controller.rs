//! Ordinary source Traffic.update. Host providers preserve snapshot/live ordering.
use super::*;
use super::rail_crossing::entry;
use std::collections::{HashMap, HashSet};
#[path="controller/external_motion.rs"]
mod external_motion;
mod tram_meeting;
pub(super) mod narrow;
pub use external_motion::MotionIntent;

// Fresh route-driven heavy vehicles are published before their first update.
// Use the same axle chord for both centre and heading as the first update.
pub(super) fn initialise_heavy_centre(car: &mut Car, route: &Route) {
    if let Some(reference) = external_motion::heavy_reference(car) {
        let p = route.lookahead(0.).p;
        let (x, y, angle) = heavy_centre(route, p, reference);
        car.x = x;
        car.y = y;
        car.h = angle;
    }
}

// Ordinary constructors use the surveyed lane even if the station
// reaches past the trimmed end. Long vehicles use the same axle chord
// as initialise_heavy_centre, relative to their rear cursor.
pub(super) fn spawn_alignment(route: &Route, kind: &str) -> (PathPoint, f64) {
    if let Some((class, axles)) = crate::vehicle::traffic_long_axles(kind)
        && let Some(reference) = external_motion::axle_reference(class, axles)
    {
        let mut rear = route.lookahead(0.).p;
        rear.ang = heavy_centre(route, rear, reference).2;
        (rear, reference.centre_offset)
    } else {
        (route.head().path().at(route.station()), 0.)
    }
}

fn sharp_left(leg: &RouteLeg) -> bool {
    leg.turn().is_some_and(|t| (1.1..2.6).contains(&t))
        && turn_of(leg.path().at(leg.start()).ang, leg.path().at(leg.end()).ang) > 0.
}

// A turn can be preceded by a short approach and the straight connector
// through the other carriageway. Measure distance through all of them
// from the rear cursor, including any part of the current leg already used.
fn sharp_left_exit(route: &Route, reach: f64) -> Option<&DriveEdge> {
    let legs = route.legs();
    let mut distance = legs[0].start() - route.station();
    for (i, leg) in legs.iter().take(4).enumerate() {
        if distance >= reach { break; }
        if sharp_left(leg) {
            return legs.get(i + 1)?.edge().map(Arc::as_ref);
        }
        distance += leg.end() - leg.start();
    }
    None
}

fn wide_bus_exit(edge: &DriveEdge) -> bool {
    edge.two_way() && edge.width() >= 12. && edge.raw().source_lane.is_some()
}

// A narrow exit does not have room for the bus to cut inside. Check
// the outgoing road even when a short link separates two connectors.
fn bus_left_preview(
    route: &Route,
    heading: f64,
    front: f64,
    speed: f64,
    reference: external_motion::HeavyReference,
) -> Option<f64> {
    let restart = 0.4 * (5. - speed).max(0.);
    let legs = route.legs();
    legs.iter().take(5).enumerate().find_map(|(i, leg)| {
        let edge = leg.edge()?;
        if turn_of(heading, leg.path().at(leg.start()).ang) <= 0.6 {
            return None;
        }
        let across = if edge.raw().oneway && edge.raw().lanes.unwrap_or(1.) >= 2. {
            0.
        } else if wide_bus_exit(edge)
            || (edge.two_way() && edge.width() >= 6. && edge.path().length() < front
                && turn_of(heading, leg.path().at(leg.start()).ang) > 0.9)
        {
            // A short exit link can be shorter than the wheelbase.
            // Look past the lane offset before the nose reaches the
            // opposite kerb, even if the lane is built from road width.
            edge.relative_at(leg.start()).clamp(0., 3.5)
        } else {
            return None;
        };
        let sight = front + across;
        // A short approach between two turns may not fit the axles.
        // Look through it before the front passes the bend. Stop adding
        // the rear offset once the rear itself has entered that bend.
        if (2..=3).contains(&i) && wide_bus_exit(edge)
            && legs[i - 2].edge().is_some()
            && legs[i - 2].end() - legs[i - 2].start() < reference.wheelbase
            && sharp_left(&legs[i - 1])
        {
            let extended = sight + restart + reference.centre_offset;
            if turn_of(heading, route.lookahead(extended).p.ang) > 0.6 {
                return Some(extended);
            }
        }
        (turn_of(heading, route.lookahead(sight).p.ang) > 0.6).then_some(sight + restart)
    })
}

fn heavy_centre(route: &Route, p: PathPoint, reference: external_motion::HeavyReference) -> (f64, f64, f64) {
    let f = route.lookahead(reference.wheelbase).p;
    let angle = if (f.x - p.x).hypot(f.y - p.y) > reference.wheelbase / 2. {
        (f.y - p.y).atan2(f.x - p.x)
    } else { p.ang };
    (p.x + angle.cos() * reference.centre_offset, p.y + angle.sin() * reference.centre_offset, angle)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CarKey(pub u64);
impl CarKey {
    fn valid(self) -> bool {
        self.0 == 2
            || (self.0 >> 32 > 0
                && (self.0 as u32)
                    .checked_sub(3)
                    .is_some_and(|slot| slot < 1_048_576))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarMode {
    Traffic,
    Other,
    Loose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObstacleKind {
    Car,
    Player,
    Person,
    Tram,
    Piece,
    Stop,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Obstacle {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
    pub r: f64,
    pub vx: f64,
    pub vy: f64,
    pub kind: ObstacleKind,
    pub car_key: Option<CarKey>,
    pub piece_key: Option<u64>,
}
impl Obstacle {
    fn valid(self) -> bool {
        [self.x, self.y, self.r, self.vx, self.vy]
            .into_iter()
            .all(f64::is_finite)
            && self.r >= 0.
            && self.z.is_none_or(f64::is_finite)
            && self.car_key.is_none_or(CarKey::valid)
    }
}
#[derive(Debug)]
pub struct ObstacleBuffer {
    values: Vec<Obstacle>,
    cap: usize,
    rails: Option<tram_meeting::Approach>,
}
impl ObstacleBuffer {
    pub fn clear(&mut self) {
        self.values.clear();
        self.rails = None;
    }
    /// Same frozen circle, with the heading of its own tram section.
    /// Keep a stopped tram distinguishable from a queue in our own lane.
    pub fn push_rail(&mut self, o: Obstacle, tangent: Point) -> Result<(), NetworkError> {
        self.push(o)?;
        if let Some(approach) = &mut self.rails {
            approach.observe(o, tangent);
        }
        Ok(())
    }
    pub fn push(&mut self, o: Obstacle) -> Result<(), NetworkError> {
        if !o.valid() {
            return Err(NetworkError::Invalid("traffic obstacle"));
        }
        if self.values.len() >= self.cap {
            return Err(NetworkError::Limit("traffic obstacles"));
        }
        self.values.push(o);
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct ExternalCar {
    pub key: CarKey,
    pub mode: CarMode,
    pub h: f64,
    pub length: f64,
    pub working: bool,
    pub bin_round: bool,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Emergency {
    pub key: Option<CarKey>,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    pub gz: Option<f64>,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct SignalAhead {
    pub distance: f64,
    pub held: bool,
}
type SignalFn<'a> = dyn FnMut(&Route, f64, f64) -> Result<SignalAhead, NetworkError> + 'a;
type DriverSignalFn<'a> = dyn FnMut(&Route, f64, f64, bool) -> Result<SignalAhead, NetworkError> + 'a;
type RailQueueFn<'a> = dyn FnMut(&Agent, Option<SignalAhead>) -> Result<Option<entry::Entry>, NetworkError> + 'a;
type RailAimFn<'a> = dyn Fn(&Agent, Point, Point, f64) -> Option<f64> + 'a;
pub enum SignalProvider<'a> {
    Absent,
    Query(&'a mut SignalFn<'a>),
    Driver(&'a mut DriverSignalFn<'a>),
    /// A physical crossing can be blocked even with no traffic lights.
    Street {
        lights: Option<&'a mut DriverSignalFn<'a>>,
        rail_queue: &'a mut RailQueueFn<'a>,
        rail_aim: &'a RailAimFn<'a>,
    },
}
type Near<'a> = dyn FnMut(Point, f64, &mut ObstacleBuffer) -> Result<(), NetworkError> + 'a;
pub struct ControllerInputs<'a> {
    pub near: &'a mut Near<'a>,
    /// Immutable Source parked-car metadata; no controller/body or full scratch copy.
    pub parked_cars: Option<&'a dyn Fn(CarKey)->Option<ExternalCar>>,
    pub external_cars: &'a [ExternalCar],
    pub emergencies: &'a [Emergency],
    pub signals: SignalProvider<'a>,
}
#[derive(Clone, Copy, Debug)]
pub struct ControllerLimits {
    pub obstacles: usize,
    pub external_cars: usize,
    pub emergencies: usize,
    pub pass_keys: usize,
    pub events: usize,
    pub lane_pieces: usize,
    pub bytes: usize,
}
impl Default for ControllerLimits {
    fn default() -> Self {
        Self {
            obstacles: 65_536,
            external_cars: 4096,
            emergencies: 1024,
            pass_keys: 256,
            events: 2048,
            lane_pieces: 65_536,
            bytes: 32 * 1024 * 1024,
        }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrafficEvent {
    Honk { actor: CityActorId, long: bool },
    Retired { actor: CityActorId },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PassKey {
    Car(CarKey),
    Piece(u64),
    PlayerFoot,
}
#[derive(Debug, Default)]
pub(super) struct AgentController {
    turns:narrow::State,
    crossing:entry::State,
    pub(super) taxi: Option<super::taxi::Order>,
    sides: HashMap<PassKey, bool>,
    heard: Option<f64>,
    wait: Option<f64>,
    beep: Option<f64>,
    honks: Option<u64>,
    around: Option<f64>,
    for_tram: Option<Point>,
    gone: bool,
    motion_intent: Option<MotionIntent>,
    _allocation: Option<OwnedAllocation>,
}
// HashMap's pinned bucket allocation: typed entry slots + one control byte per
// bucket;256B pays control-group tail/alignment. This is heap storage only;
// AgentController's inline header is already part of the actual Agent quote.
const PASS_TABLE_HEADER:usize=256;
fn pass_buckets(elements:usize)->Result<usize,NetworkError>{
    if elements==0{return Ok(0);}
    elements.checked_mul(8).map(|n|n.div_ceil(7)).and_then(usize::checked_next_power_of_two).map(|n|n.max(4)).ok_or(NetworkError::Limit("traffic pass bucket count"))
}
fn pass_table_bytes(buckets:usize)->Result<usize,NetworkError>{
    buckets.checked_mul(std::mem::size_of::<(PassKey,bool)>()+1).and_then(|n|n.checked_add(PASS_TABLE_HEADER)).ok_or(NetworkError::Limit("traffic pass bytes"))
}
impl AgentController{
    fn remember_side(&mut self,budget:&crate::network::GraphBudget,key:PassKey,value:bool,limit:usize)->Result<(),NetworkError>{
        if self._allocation.as_ref().is_some_and(|credit|!credit.budget().same_owner(budget)){return Err(NetworkError::Invalid("foreign traffic pass storage"));}
        if self.sides.capacity()!=0&&self._allocation.is_none(){return Err(NetworkError::Invalid("traffic pass storage owner absent"));}
        if let Some(existing)=self.sides.get_mut(&key){*existing=value;return Ok(());}
        if self.sides.len()>=limit{return Err(NetworkError::Limit("traffic pass identities"));}
        if self.sides.len()==self.sides.capacity(){
            let old=self._allocation.as_ref().map_or(0,OwnedAllocation::owned_bytes);
            let stride=std::mem::size_of::<(PassKey,bool)>()+1;
            let old_buckets=old.saturating_sub(PASS_TABLE_HEADER)/stride;
            // Tombstones may make HashMap.capacity smaller than its backing
            // table. The existing paid owner retains that actual bucket bound.
            let buckets=pass_buckets(self.sides.len()+1)?.max(old_buckets.checked_mul(2).ok_or(NetworkError::Limit("traffic pass rehash room"))?);
            let next=pass_table_bytes(buckets)?;
            let peak=old.checked_add(next).ok_or(NetworkError::Limit("traffic pass rehash bytes"))?;
            if let Some(credit)=self._allocation.as_mut(){credit.ensure_owned(0,peak)?;}else{self._allocation=Some(budget.reserve_owned(0,peak)?);}
            if self.sides.try_reserve(1).is_err(){
                if old==0{self._allocation=None;}else{self._allocation.as_mut().expect("existing pass owner").retain_owned(0,old)?;}
                return Err(NetworkError::Limit("traffic pass storage allocation"));
            }
            let actual=pass_buckets(self.sides.capacity())?;
            if actual>buckets{return Err(NetworkError::Limit("traffic pass paid table capacity"));}
            // try_reserve has completed and the old backing table is gone.
            // Newly rehashed tables have their complete unfragmented capacity.
            self._allocation.as_mut().expect("prepaid pass owner").retain_owned(0,pass_table_bytes(actual)?)?;
        }
        self.sides.insert(key,value);Ok(())
    }
}
#[derive(Debug)]
pub(super) struct Scratch {
    tick:u64, run_obstacles:ObstacleBuffer,run_credit:Option<OwnedAllocation>,
    limits: ControllerLimits,
    obstacles: ObstacleBuffer,
    lane: Vec<f64>,
    pieces: Vec<[f64; 6]>,
    out: HashSet<CarKey>,
    index: HashMap<CarKey, usize>,
    external: HashMap<CarKey, ExternalCar>,
    seen: HashSet<PassKey>,
    memo: HashMap<CarKey, f64>,
    events: Vec<TrafficEvent>,
    allowed: Vec<bool>,
    migrated: Vec<bool>,
    // Freeze the position before any driver advances this tick.
    committed: Vec<(CarKey, Point)>,
    pub(super) bus_detour:Option<crate::buses::Detour>,
    pub(super) bus_probe:Option<crate::buses::Run>,
    pub(super) bus_options:Option<Vec<Arc<DriveEdge>>>,
    pub(super) bus_options_memory:Option<GraphMemory>,
    _allocation: OwnedAllocation,
    /// Actual backing allocations of lane + pieces, included in _allocation.
    lane_bytes:usize,
}
const _:()=assert!(std::mem::size_of::<Scratch>()<=4096);
const LANE_PIECE_GROWTH_BYTES:usize=2*(5*std::mem::size_of::<f64>()+std::mem::size_of::<[f64;6]>());
impl Scratch {
    fn new(g: &DriveGraph, agents: usize, limits: ControllerLimits) -> Result<Self, NetworkError> {
        if limits.lane_pieces > 65_536 {
            return Err(NetworkError::Limit("traffic lane pieces"));
        }
        let bytes = limits
            .obstacles
            .checked_mul(std::mem::size_of::<Obstacle>() * 2)
            .and_then(|n| n.checked_add(limits.external_cars.checked_mul(320)?))
            .and_then(|n| n.checked_add(agents.checked_mul(193 + std::mem::size_of::<(CarKey, Point)>())?))
            .and_then(|n| n.checked_add(limits.pass_keys.checked_mul(64)?))
            .and_then(|n| n.checked_add(limits.events.checked_mul(64)?))
            .and_then(|n| n.checked_add(agents.div_ceil(8).checked_add(64)?))
            .and_then(|n| n.checked_add(4096))
            .ok_or(NetworkError::Limit("traffic controller bytes"))?;
        // Preserve the complete semantic maximum and historical byte guard.
        // Empty Vecs own no lane backing storage until the real route asks.
        if bytes.checked_add(limits.lane_pieces.checked_mul(LANE_PIECE_GROWTH_BYTES).ok_or(NetworkError::Limit("traffic lane bytes"))?).is_none_or(|n|n>limits.bytes){return Err(NetworkError::Limit("traffic controller bytes"));}
        let allocation = g.budget().reserve_owned(0, bytes)?;
        Ok(Self {
            tick:0,run_obstacles:ObstacleBuffer{values:Vec::new(),cap:limits.obstacles,rails:None},run_credit:None,
            limits,
            obstacles: ObstacleBuffer {
                values: Vec::new(),
                cap: limits.obstacles,
                rails: None,
            },
            lane: Vec::new(),
            pieces: Vec::new(),
            out: HashSet::new(),
            index: HashMap::new(),
            external: HashMap::new(),
            seen: HashSet::new(),
            memo: HashMap::new(),
            events: Vec::new(),
            allowed: Vec::with_capacity(agents),
            migrated: Vec::with_capacity(agents),
            committed: Vec::with_capacity(agents),
            bus_detour:None,
            bus_probe:None,
            bus_options:None,
            bus_options_memory:None,
            _allocation: allocation,
            lane_bytes:0,
        })
    }
    fn event(&mut self, event: TrafficEvent) -> Result<(), NetworkError> {
        if self.events.len() >= self.limits.events {
            return Err(NetworkError::Limit("traffic events"));
        }
        self.events.push(event);
        Ok(())
    }
}
impl Traffic {
    /// Explicit native readiness hold, before the host freezes obstacle circles.
    /// Identity, route and every controller timer remain intact. Calling the
    /// guarded update also applies this hold before any actor can see another.
    pub fn hold_unready(&mut self, can_advance: &mut impl FnMut(&Agent) -> bool) -> usize {
        let mut held = 0;
        for a in &mut self.agents {
            if !can_advance(a) {
                hold(a);
                held += 1;
            }
        }
        held
    }
    pub fn track_support(&mut self, world: &impl crate::play::Ground) -> Result<(), NetworkError> {
        self.track_support_guarded(world, &mut |_| true)
    }
    /// Preserve a held actor's last actual support; never query a missing tile
    /// for a replacement floor. The predicate must be stable for this call.
    pub fn track_support_guarded(
        &mut self,
        world: &impl crate::play::Ground,
        can_track: &mut impl FnMut(&Agent) -> bool,
    ) -> Result<(), NetworkError> {
        if self
            .agents
            .iter()
            .any(|a| can_track(a) && !world.ready(a.vehicle.car.x, a.vehicle.car.y))
        {
            return Err(NetworkError::Invalid("unready traffic support"));
        }
        for a in &mut self.agents {
            if !can_track(a) {
                continue;
            }
            a.vehicle
                .support
                .track(world, a.vehicle.car.x, a.vehicle.car.y);
        }
        Ok(())
    }
    pub fn prepare_controller(
        &mut self,
        g: &DriveGraph,
        limits: ControllerLimits,
    ) -> Result<(), NetworkError> {
        if self
            .agents
            .first()
            .is_some_and(|a| !g.owns_edge(a.route.head()))
        {
            return Err(NetworkError::Invalid("foreign controller graph"));
        }
        if self.controller.is_some() {
            return Err(NetworkError::Invalid("controller already prepared"));
        }
        self.controller = Some(Scratch::new(g, self.limits.agents, limits)?);
        Ok(())
    }
    /// Providers refer to one immutable obstacle-index snapshot, with car keys
    /// resolving live ordered traffic state. Error can leave a partial step;
    /// the host must stop/report it rather than continue another controller.
    pub fn update(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        inputs: &mut ControllerInputs<'_>,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<&[TrafficEvent], NetworkError> {
        self.update_guarded(g, dt, inputs, r, &mut |_| true)
    }
    /// Native admission over the unchanged source controller. A denied actor
    /// stops before every live-state lookup and skips movement/timers/RNG. The
    /// host's frozen obstacle snapshot must already contain the held velocity;
    /// call hold_unready with the same stable predicate before constructing it.
    pub fn update_guarded(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        inputs: &mut ControllerInputs<'_>,
        r: &mut dyn FnMut() -> f64,
        can_advance: &mut impl FnMut(&Agent) -> bool,
    ) -> Result<&[TrafficEvent], NetworkError> {
        self.update_motion(g, dt, inputs, r, can_advance, None, None)
    }
    pub fn update_guarded_with_external(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        inputs: &mut ControllerInputs<'_>,
        r: &mut dyn FnMut() -> f64,
        can_advance: &mut impl FnMut(&Agent) -> bool,
        external: &mut impl FnMut(&Agent)->bool,
    ) -> Result<&[TrafficEvent], NetworkError> {
        self.update_observed(g, dt, inputs, r, can_advance, external, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_observed(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        inputs: &mut ControllerInputs<'_>,
        r: &mut dyn FnMut() -> f64,
        can_advance: &mut impl FnMut(&Agent) -> bool,
        external: &mut impl FnMut(&Agent)->bool,
        observe: Option<SpeedObserver<'_>>,
    ) -> Result<&[TrafficEvent], NetworkError> {
        self.update_motion(g, dt, inputs, r, can_advance, Some(external), observe)
    }

    // Only a host with an external mover can hand a route follower's
    // computed velocity to physics on the next step. Preserve the
    // original path projection for a standalone Source controller.
    #[allow(clippy::too_many_arguments)]
    fn update_motion(
        &mut self,
        g: &DriveGraph,
        dt: f64,
        inputs: &mut ControllerInputs<'_>,
        r: &mut dyn FnMut() -> f64,
        can_advance: &mut impl FnMut(&Agent) -> bool,
        mut mover: Option<&mut dyn FnMut(&Agent) -> bool>,
        observe: Option<SpeedObserver<'_>>,
    ) -> Result<&[TrafficEvent], NetworkError> {
        if !dt.is_finite() || dt < 0. {
            return Err(NetworkError::Invalid("traffic dt"));
        }
        let mut work = self
            .controller
            .take()
            .ok_or(NetworkError::Invalid("traffic controller not prepared"))?;
        let result = (|| {
            if self
                .agents
                .first()
                .is_some_and(|a| !g.owns_edge(a.route.head()))
            {
                return Err(NetworkError::Invalid("foreign controller graph"));
            }
            if inputs.external_cars.len() > work.limits.external_cars
                || inputs.emergencies.len() > work.limits.emergencies
            {
                return Err(NetworkError::Limit("traffic frame inputs"));
            }
            work.events.clear();
            work.tick=work.tick.checked_add(1).ok_or(NetworkError::Limit("traffic tick"))?;
            work.index.clear();
            work.out.clear();
            work.external.clear();
            work.allowed.clear();
            work.migrated.clear();
            work.committed.clear();
            for (i, a) in self.agents.iter_mut().enumerate() {
                let allowed = can_advance(a);
                a.controller.turns.begin(&a.route,a.vehicle.car.dimensions().length,allowed);
                a.controller.crossing.begin(allowed);
                let migrated = mover.as_mut().is_some_and(|owns| owns(a));
                if migrated != a.vehicle.car.external_motion.is_some(){return Err(NetworkError::Invalid("traffic external mover ownership"));}
                work.migrated.push(migrated);
                if !allowed {
                    hold(a);
                }
                work.allowed.push(allowed);
                let key = CarKey(a.vehicle.id().encoded());
                work.index.insert(key, i);
                if a.controller.crossing.committed() {
                    let car = &a.vehicle.car;
                    work.committed.push((key, [car.x, car.y]));
                }
                if a.off.abs() > 0.3 {
                    work.out.insert(key);
                }
            }
            for c in inputs.external_cars {
                if !c.key.valid()
                    || ![c.h, c.length].into_iter().all(f64::is_finite)
                    || c.length <= 0.
                    || work.index.contains_key(&c.key)
                    || work.external.insert(c.key, *c).is_some()
                {
                    return Err(NetworkError::Invalid("external traffic car"));
                }
            }
            for q in inputs.emergencies {
                if ![q.x, q.y, q.h, q.vx, q.vy].into_iter().all(f64::is_finite)
                    || q.gz.is_some_and(|v| !v.is_finite())
                    || q.key.is_some_and(|k| !k.valid())
                {
                    return Err(NetworkError::Invalid("traffic emergency"));
                }
            }
            let index = std::mem::take(&mut work.index);
            let external = std::mem::take(&mut work.external);
            let stepped = (|| {
                for i in 0..self.agents.len() {
                    if !work.allowed[i] {
                        continue;
                    }
                    work.memo.clear();
                    let (before, tail) = self.agents.split_at_mut(i);
                    let (a, after) = tail.split_first_mut().unwrap();
                    let others = Others {
                        before,
                        after,
                        at: i,
                        index: &index,
                        external: &external,
                        parked:inputs.parked_cars,
                    };
                    step(a, g, &others, &mut work, dt, inputs, r, mover.is_some(), observe)?;
                }
                Ok(())
            })();
            work.index = index;
            work.external = external;
            stepped?;
            for a in &self.agents {
                if a.controller.gone {
                    work.event(TrafficEvent::Retired {
                        actor: a.vehicle.id(),
                    })?;
                }
            }
            self.agents.retain(|a| !a.controller.gone);
            Ok(())
        })();
        self.controller = Some(work);
        result?;
        Ok(&self.controller.as_ref().unwrap().events)
    }
}
fn hold(a: &mut Agent) {
    if a.vehicle.car.external_motion.is_some() || a.vehicle.patrol_import_pending(){a.controller.motion_intent=Some(MotionIntent{target:[a.vehicle.car.x,a.vehicle.car.y],heading:a.vehicle.car.h,speed:0.,braking:true});return;}
    a.vehicle.car.vx = 0.;
    a.vehicle.car.vy = 0.;
    a.speed = 0.;
    a.vehicle.car.braking = true;
}
/// A read-only view of the last traffic decision. The front key identifies
/// only a controlled traffic agent. Player, people and scenery have no key here.
#[derive(Debug, serde::Serialize)]
pub struct QueueObservation {
    front: Option<String>,
    wait: Option<f64>,
    around: Option<f64>,
    honks: Option<u64>,
    for_tram: Option<Point>,
    signal: bool,
    passing: bool,
    narrow_wait: bool,
}

impl Agent {
    pub fn queue_observation(&self) -> QueueObservation {
        let c = &self.controller;
        QueueObservation {
            front: c.turns.behind.map(|key| key.0.to_string()),
            wait: c.wait, around: c.around, honks: c.honks, for_tram: c.for_tram,
            signal: c.turns.signal, passing: c.turns.passing, narrow_wait: c.turns.waiting(),
        }
    }

    pub(super) fn committed_to_crossing(&self, level: i32, start: Point) -> bool {
        self.controller.crossing.committed_at(level, start)
    }

    pub fn for_tram(&self) -> Option<Point> {
        self.controller.for_tram
    }
}
struct Others<'a> {
    before: &'a [Agent],
    after: &'a [Agent],
    at: usize,
    index: &'a HashMap<CarKey, usize>,
    external: &'a HashMap<CarKey, ExternalCar>,
    parked:Option<&'a dyn Fn(CarKey)->Option<ExternalCar>>,
}
impl Others<'_> {
    fn agent(&self, key: CarKey) -> Option<&Agent> {
        let i = *self.index.get(&key)?;
        if i < self.at {
            self.before.get(i)
        } else if i > self.at {
            self.after.get(i - self.at - 1)
        } else {
            None
        }
    }
    fn car(&self, key: CarKey) -> Option<ExternalCar> {
        self.agent(key)
            .map(|a| ExternalCar {
                key,
                mode: CarMode::Traffic,
                h: a.vehicle.car.h,
                length: a.vehicle.car.dimensions().length,
                working: a.vehicle.car.working,
                bin_round: a.vehicle.car.bin_round,
            })
            .or_else(|| self.external.get(&key).copied())
            .or_else(||self.parked.and_then(|get|get(key)))
    }
}
fn current_id(a: &Agent) -> Option<&str> {
    a.route.legs()[0].edge().map(|e| e.raw().id.as_str())
}
fn merge_progress(route: &Route) -> [Option<(&str, f64, f64)>; 2] {
    let mut result = [None, None];
    let mut d = -route.station();
    let mut roads = 0;
    for (i, l) in route.legs().iter().enumerate() {
        if i > 0 {
            d -= l.start();
        }
        if let Some(e) = l.edge() {
            let old = roads;
            roads += 1;
            if old
                >= if route.legs()[0].edge().is_some() {
                    2
                } else {
                    1
                }
            {
                break;
            }
            result[roads - 1] = Some((e.raw().id.as_str(), d, d + l.start()));
        }
        d += l.end();
    }
    result
}
fn merge_distance(a: &Agent, other: &Agent, other_index: usize, index: usize) -> f64 {
    if current_id(a).is_some() && current_id(a) == current_id(other) {
        if !other.vehicle.car.working && (a.controller.turns.passing || other.controller.turns.passing){
            let centre=|b:&Agent| b.route.station()+external_motion::heavy_reference(&b.vehicle.car).map_or(0.,|h|h.centre_offset);
            return centre(other)-centre(a);
        }
        return 0.;
    }
    let here = merge_progress(&a.route);
    let there = merge_progress(&other.route);
    let (mut common, mut delta, mut entry, mut shared) = (0, 0., 0., "");
    for ha in here.into_iter().flatten() {
        for th in there.into_iter().flatten() {
            if ha.0 == th.0 {
                common += 1;
                shared = ha.0;
                delta = ha.1 - th.1;
                entry = ha.2;
            }
        }
    }
    let horizon = a.vehicle.car.dimensions().length / 2. + 9. + a.speed * 1.6;
    let waiting = other.speed < 0.3 && current_id(other).is_some_and(|id| id != shared);
    if common != 1 || entry > horizon || waiting {
        0.
    } else if f64::abs(delta) > 1e-6 {
        delta
    } else if other_index < index {
        1e-6
    } else {
        -1e-6
    }
}
fn straight_on(route: &Route) -> f64 {
    let mut d = 0.;
    for (i, l) in route.legs().iter().enumerate() {
        if d >= 60. {
            break;
        }
        if l.edge().is_none() && l.turn().unwrap_or(0.) > 0.35 {
            return if i == 0 { f64::NEG_INFINITY } else { d + 2. };
        }
        d += l.end() - if i == 0 { route.station() } else { l.start() };
    }
    d + 2.
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(v))
}
fn apart(a: Option<f64>, b: Option<f64>) -> bool {
    matches!((a,b),(Some(a),Some(b))if(a-b).abs()>3.)
}
fn cached_merge(
    a: &Agent,
    other: &Others<'_>,
    memo: &mut HashMap<CarKey, f64>,
    key: CarKey,
) -> f64 {
    if other.car(key).is_none_or(|c| c.mode != CarMode::Traffic) {
        return 0.;
    }
    if let Some(value) = memo.get(&key) {
        return *value;
    }
    let value = other.agent(key).map_or(0., |b| {
        merge_distance(a, b, *other.index.get(&key).unwrap(), other.at)
    });
    memo.insert(key, value);
    value
}
/// SAME Graph lease; covers both old backing arrays plus the new allocation
/// until try_reserve_exact returns and the old array has actually gone away.
fn grow_lane_buffer<T>(buffer:&mut Vec<T>,needed:usize,maximum:usize,credit:&mut OwnedAllocation,lane_bytes:&mut usize,byte_limit:usize)->Result<(),NetworkError>{
    if needed>maximum{return Err(NetworkError::Limit("traffic lane pieces"));}
    if needed<=buffer.capacity(){return Ok(());}
    let stride=std::mem::size_of::<T>();
    let old_buffer=buffer.capacity().checked_mul(stride).ok_or(NetworkError::Limit("traffic lane bytes"))?;
    let next=needed.max(buffer.capacity().checked_mul(2).ok_or(NetworkError::Limit("traffic lane capacity"))?).max(4).min(maximum);
    let new_buffer=next.checked_mul(stride).ok_or(NetworkError::Limit("traffic lane bytes"))?;
    let old=credit.owned_bytes();
    let base=old.checked_sub(*lane_bytes).ok_or(NetworkError::Invalid("traffic lane credit owner"))?;
    let peer=lane_bytes.checked_sub(old_buffer).ok_or(NetworkError::Invalid("traffic lane backing owner"))?;
    let peak=old.checked_add(new_buffer).filter(|n|*n<=byte_limit).ok_or(NetworkError::Limit("traffic lane growth bytes"))?;
    credit.ensure_owned(0,peak)?;
    if buffer.try_reserve_exact(next-buffer.len()).is_err(){credit.retain_owned(0,old)?;return Err(NetworkError::Limit("traffic lane allocation"));}
    if buffer.capacity()>next{
        // Vec uses the pinned Global allocator (exact Layout capacity). Fail
        // closed even if that contract changes: discard private scratch before
        // returning any credit; no oversized buffer survives this refusal.
        drop(std::mem::take(buffer));*lane_bytes=peer;credit.retain_owned(0,base+peer)?;
        return Err(NetworkError::Limit("traffic lane actual capacity"));
    }
    let actual=buffer.capacity().checked_mul(stride).ok_or(NetworkError::Limit("traffic lane bytes"))?;
    *lane_bytes=peer.checked_add(actual).ok_or(NetworkError::Limit("traffic lane owner bytes"))?;
    credit.retain_owned(0,base+*lane_bytes)?;
    Ok(())
}
mod lane_pieces;

fn prepare_lane(a: &Agent, reach: f64, work: &mut Scratch) -> Result<[f64; 5], NetworkError> {
    let length = a.vehicle.car.dimensions().length;
    let count = a.route.ahead_bounded_with_growth(
        length / 2. + 3.,reach + 4.,&mut work.lane,work.limits.lane_pieces,
        |lane,needed|grow_lane_buffer(lane,needed,work.limits.lane_pieces*5,&mut work._allocation,&mut work.lane_bytes,work.limits.bytes),
    )?;
    if count > work.limits.lane_pieces {
        return Err(NetworkError::Limit("traffic lane pieces"));
    }
    let count = lane_pieces::merge(work.lane[..count * 5].as_chunks_mut::<5>().0);
    grow_lane_buffer(&mut work.pieces,count,work.limits.lane_pieces,&mut work._allocation,&mut work.lane_bytes,work.limits.bytes)?;
    work.pieces.clear();
    if count <= 1 {
        return Ok([count as f64, 0., 0., 0., 0.]);
    }
    for p in work.lane[..count * 5].as_chunks::<5>().0 {
        let ux = p[2] - p[0];
        let uy = p[3] - p[1];
        work.pieces.push([
            p[0],
            p[1],
            ux,
            uy,
            crate::interaction::distance(ux, uy),
            p[4],
        ]);
    }
    let here = a.route.legs()[0].path().at(a.route.station());
    let hx = here.ang.cos();
    let hy = here.ang.sin();
    let mut bounds = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut take = |x: f64, y: f64| {
        let al = (x - here.x) * hx + (y - here.y) * hy;
        let la = (x - here.x) * hy - (y - here.y) * hx;
        bounds[0] = bounds[0].min(al);
        bounds[1] = bounds[1].max(al);
        bounds[2] = bounds[2].min(la);
        bounds[3] = bounds[3].max(la);
    };
    for p in work.lane[..count * 5].as_chunks::<5>().0 {
        take(p[0], p[1]);
        take(p[2], p[3]);
    }
    if work
        .pieces
        .iter()
        .any(|p| !(p[4] > 0. && p[4] < f64::INFINITY))
    {
        bounds = [
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
        ];
    } else {
        let p = work.pieces[0];
        let back = 0_f64.min(-(length / 2. + 0.5 + 1.5) - p[5]);
        if back < 0. {
            take(p[0] + p[2] * back / p[4], p[1] + p[3] * back / p[4]);
        }
        let p = work.pieces[count - 1];
        let on = reach + 1.5 - p[5];
        if on > p[4] {
            take(p[0] + p[2] * on / p[4], p[1] + p[3] * on / p[4]);
        }
    }
    Ok([count as f64, bounds[0], bounds[1], bounds[2], bounds[3]])
}
type SpeedObserver<'a> = &'a dyn Fn(&Agent, SpeedDecision);

/// Observed by the host only for this controller solve. No actor retains
/// obstacle history or acquires another movement authority.
#[derive(Debug)]
pub struct SpeedDecision {
    pub blocker: Option<Obstacle>,
    pub still: Option<Obstacle>,
    pub gap: f64,
    pub still_gap: f64,
    pub room: bool,
    pub before_obstacle: f64,
    pub after_obstacle: f64,
    pub after_passing: f64,
    pub signal_distance: Option<f64>,
    pub after_signal: f64,
    pub narrow_limit: Option<f64>,
    pub before_physical: f64,
    pub target: f64,
    pub crossing_brake: bool,
    pub rail_queue: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
fn step(
    a: &mut Agent,
    g: &DriveGraph,
    other: &Others<'_>,
    work: &mut Scratch,
    dt: f64,
    inputs: &mut ControllerInputs<'_>,
    r: &mut dyn FnMut() -> f64,
    handoff_enabled: bool,
    observe: Option<SpeedObserver<'_>>,
) -> Result<(), NetworkError> {
    let migrated = work.migrated[other.at];
    // Police.rejoin runs after the chase solve, before Traffic.update.
    // Produce the next control just as for post-solve births. A translated
    // route pose here would invalidate the very body we must import.
    let birth_step = a.police_birth_step || a.vehicle.patrol_import_pending()
        || a.refuse.as_ref().is_some_and(|collection| collection.birth_step);
    let blocked_turn = if migrated && !birth_step && matches!(inputs.signals, SignalProvider::Street { .. }) {
        tram_meeting::avoid_closed_exit(a, g, other, &mut work.obstacles, inputs.near, r)?
    } else { None };
    let awaiting_exit = migrated && a.route.awaiting_exit(g, r)?;
    let key = CarKey(a.vehicle.id().encoded());
    if migrated{a.speed=(a.vehicle.car.vx*a.vehicle.car.h.cos()+a.vehicle.car.vy*a.vehicle.car.h.sin()).max(0.);}
    let c = &a.vehicle.car;
    let shape = c.dimensions();
    let (length, width) = (shape.length, shape.width);
    let look = a.route.lookahead(6. + a.speed * 1.2);
    let app = a.controller.taxi.as_ref().is_some_and(|order| order.firm.app());
    let mut crossing_brake = false;
    let mut target = if app { (look.limit * 1.4).min(c.vmax() * 0.9) }
        else { (look.limit * a.cruise).min(c.vmax() * 0.75) };
    let (fx, fy) = (c.h.cos(), c.h.sin());
    let reach = length / 2. + 5. + a.speed * 1.6;
    let here = a.route.legs()[0].path().at(a.route.station());
    // The tight bend before an intersection may be inside the lane,
    // where it has no turn speed of its own. A physical rider still
    // needs to brake before it, and look through the next short link.
    let rider_bend = migrated && c.two_wheel().is_some() && {
        let mid = a.route.lookahead(6. + a.speed * 0.4).p;
        turn_of(here.ang, look.p.ang).abs() > 0.6
            || turn_of(here.ang, mid.ang).abs() > 0.6
            || turn_of(c.h, here.ang).abs() > 0.6
    };
    if rider_bend {
        target = target.min(4.5);
    }
    let (hx, hy) = (here.ang.cos(), here.ang.sin());
    let edge = a.route.legs()[0].edge();
    let keep_left = if edge.is_some_and(|e| e.raw().oneway) {
        0.
    } else {
        -0.5
    };
    let along0 = edge.map_or(f64::NEG_INFINITY, |_| {
        a.route.legs()[0].end() - a.route.station() + 2.
    });
    // A parked car just past a straight junction needs a passing side
    // before we reach the connector (traffic.ts straightOn).
    let straight = straight_on(&a.route);
    let cw=edge.map_or(0.,|e|e.stretch_at(a.route.station()).width);
    let rel=edge.map_or(0.,|e|e.relative_at(a.route.station()));
    let room_l=edge.map_or(3.2,|_|rel+cw/2.-width/2.);
    let room_r=edge.map_or(0.5,|_|cw/2.-rel-width/2.);
    let kerbs=edge.and_then(|e|e.raw().source_lane.as_ref()).and_then(|l|l.kerbs);
    let left=3.2_f64.min(kerbs.map_or(room_l,|k|rel+k[1]-width/2.));
    let mut right=3.2_f64.min(kerbs.map_or(room_r,|k|k[0]-rel-width/2.).max(0.));
    let nominal=if room_r>=0.{0.}else if room_l+room_r>=0.{room_r}else{(room_r-room_l)/2.};
    let mut meet_slow=false;
    let physical_bus = migrated && a.bus.is_some() && !edge.is_some_and(|e| e.raw().oneway);
    let mut meeting = f64::NEG_INFINITY;
    // A divided tram roadway may be surveyed as one strip of pavement.
    // Ask for the right-hand running line before the first approaching
    // tram forces a stop. The usual obstacle and kerb limits still win.
    let carry = edge.is_none() && a.off > 0.2
        && a.route.legs()[0].turn().is_some_and(|turn| turn < 0.35);
    if a.kerb.is_none() && (edge.is_some() || carry)
        && let SignalProvider::Street { rail_aim, .. } = &inputs.signals
        && {
            let raw = a.route.head().raw();
            (migrated && !carry && raw.hw == "busway")
                || (c.four_wheel().is_some() && (migrated || a.speed >= 1. || a.off > 0.2)
                    && super::rail_crossing::running_kerb(a.route.head()).is_some())
        }
    {
        // On a surveyed pair of tracks the path follower reaches
        // the tram's braking envelope before the R2 handoff. Take
        // a running line on the right track while still moving.
        let e = a.route.head();
        let mut room = if carry { a.off } else { right.min(a.off) };
        if (migrated || a.speed >= 1.) && !carry {
            room = tram_meeting::pass_room(e.raw(), e.lane_offset(), width, right);
        } else if carry && e.raw().source_lane.is_none()
            && let Some(next) = a.route.legs().get(1)
            && next.edge().is_some()
            && a.route.legs()[0].turn().is_some_and(|t| t < 0.1)
        {
            // A long, straight connector can consume the whole approach
            // to a meeting. Only continue a move already begun, with
            // the next lane on this same axis and the same kerb limit.
            let p = next.path().at(next.start());
            let lateral = (p.x - here.x) * hy - (p.y - here.y) * hx;
            if lateral.abs() < 0.3 && turn_of(here.ang, p.ang).abs() < 0.1 {
                let s = next.start();
                let clear = e.stretch_at(s).width * 0.5 - e.relative_at(s) - width * 0.5;
                room = room.max(tram_meeting::pass_room(e.raw(), e.lane_offset(), width, clear));
            }
        }
        if let Some(offset) = rail_aim(a, [here.x, here.y], [hx, hy], room) {
            meeting = offset;
        }
    }
    // A long chassis can have its front on the outgoing pair of tracks
    // while the rear route reference is still on the turning connector.
    // Once aligned, take the running side of that surveyed lane. Use the
    // same pavement, parking and kerb checks as traffic already on it.
    if migrated && edge.is_none() && a.kerb.is_none()
        && let Some(reference) = external_motion::heavy_reference(c)
        && let SignalProvider::Street { rail_aim, .. } = &inputs.signals
        && let Some(next) = a.route.legs().get(1)
        && let Some(out) = next.edge()
        && out.raw().hw == "residential" && out.raw().oneway
        && a.route.legs()[0].end() - a.route.station() <= reference.centre_offset + length * 0.5 + 2.
    {
        let p = next.path().at(next.start());
        if turn_of(c.h, p.ang).abs() < 0.48
            && turn_of(here.ang, p.ang).abs() < 0.32
            && let Some(side) = rail_aim(a, [p.x, p.y], [p.ang.cos(), p.ang.sin()], 3.2)
        {
            let remaining = a.route.legs()[0].end() - a.route.station();
            let nose = reference.centre_offset + length * 0.5;
            let share = ((nose + 2. - remaining) / 4.).clamp(0., 1.);
            meeting = meeting.max(share * side);
            right = right.max(side);
        }
    }
    // Only the surveyed running line can replace the unshifted
    // speed preview. A request to move aside is not itself free space.
    let running_line = meeting;
    let mut parked_corners = external_motion::ParkedCorners::default();
    let (mut pieces, mut box_bounds, mut box_margin) = (-1_i64, [0.; 4], 0.);
    let (mut gap, mut blocker) = (f64::INFINITY, None::<Obstacle>);
    let mut queue_ahead = false;
    let (mut lo, mut hi, mut still_gap, mut still) = (
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::INFINITY,
        None::<Obstacle>,
    );
    let (mut oncoming, mut passing_you, mut nudge) = (false, false, f64::INFINITY);
    work.seen.clear();
    work.obstacles.clear();
    if a.kerb.is_none() {
        let mut rails = tram_meeting::Approach::new(
            [here.x, here.y], [hx, hy], length, width, reach + 8.,
        );
        // Both path-following and physical traffic must yield before a
        // left turn. Use the same planned connector as the speed decision.
        // Two-wheel users can also turn across a tram or overtake
        // inside its sweep. Use their own (narrower) footprint.
        rails.level(a.vehicle.support.height);
        rails.preview([c.x,c.y],a.speed,[look.p.x,look.p.y],look.p.ang);
        work.obstacles.rails=Some(rails);
    }
    (inputs.near)([c.x, c.y], reach + 8., &mut work.obstacles)?;
    if let Some(rails) = &work.obstacles.rails {
        crossing_brake=rails.yield_to_tram();
        if migrated && (edge.is_some() || straight > 0.) {
            // Keep the pass through a straight connector. Do not lose the
            // lateral request just because the next lane has a new origin.
            meeting = meeting.max(rails.offset());
        }
    }
    let right=if meeting>0. {
        if let Some(e)=edge {
            tram_meeting::pass_room(e.raw(),e.lane_offset(),width,right)
        }else{
            // The surveyed running line is checked on the actual
            // pavement. A tram alone cannot authorize extra space.
            right.max(a.off).max(running_line)
        }
    }else{right};
    for oi in 0..work.obstacles.values.len() {
        let o = work.obstacles.values[oi];
        let c = &a.vehicle.car;
        let dx = o.x - c.x;
        let dy = o.y - c.y;
        if dx.abs() > reach + 8.
            || dy.abs() > reach + 8.
            || o.car_key == Some(key)
            || apart(o.z, a.vehicle.support.height)
        {
            continue;
        }
        let oc = o
            .car_key
            .map(|k| {
                other
                    .car(k)
                    .ok_or(NetworkError::Invalid("missing live obstacle car"))
            })
            .transpose()?;
        let vv = o.vx * o.vx + o.vy * o.vy;
        // A long chassis needs to start aligning with the kerb before
        // the nearer car-following threshold calls for a full stop.
        if !queue_ahead && vv < 0.25 && o.kind == ObstacleKind::Car
            && oc.is_some_and(|car| car.mode == CarMode::Traffic)
            && dx * hx + dy * hy > 0.
            && (dx * hy - dy * hx).abs() < width * 0.5 + o.r
        {
            queue_ahead = true;
        }
        let ov = if vv < 0.08 {
            0.
        } else {
            crate::interaction::distance(o.vx, o.vy)
        };
        // Passing and jam recovery can drop a loose obstacle from
        // consideration once its map lane diverges. Do not push another
        // body on the real bumper during those attempts. A checked
        // retreat can still back away.
        if migrated && !crossing_brake && a.speed < 1.5 && ov < 0.3
            && o.kind == ObstacleKind::Car
            && oc.is_some_and(|car| car.mode == CarMode::Loose)
            && external_motion::at_front_bumper([dx,dy],[fx,fy],length,width,o.r)
        {
            crossing_brake = true;
        }
        if migrated && !crossing_brake && o.kind == ObstacleKind::Car && ov > 1.
            && oc.is_some_and(|car| car.mode == CarMode::Traffic)
            && work.obstacles.rails.as_ref().is_some_and(|p| p.yield_to_oncoming(o, ov))
        {
            crossing_brake = true;
        }
        if migrated && a.controller.taxi.is_some() && !crossing_brake
            && o.kind == ObstacleKind::Car && ov > 1.
            && dx * fx + dy * fy > 0. && (o.vx * fy - o.vy * fx).abs() > 1.
        {
            // Moving cross traffic can cut across the front of a physical
            // cab before its centre enters the Source lane test. Preserve
            // every driver rule and only constrain the physical speed request.
            let radius = o.r + a.vehicle.collision_radius();
            crossing_brake = a.vehicle.collision_offsets().any(|offset| {
                external_motion::crossing_conflict(
                    [dx - offset * fx, dy - offset * fy],
                    [o.vx - c.vx, o.vy - c.vy],
                    radius,
                    a.speed,
                )
            });
        }
        if physical_bus && o.kind == ObstacleKind::Car
            && let Some(car) = oc
            && car.mode == CarMode::Traffic && (car.h - c.h).cos() < -0.85
            && other.agent(car.key).is_some_and(|b| b.bus.is_some())
            && let Some(offset) = external_motion::bus_meeting_offset(
                dx * fx + dy * fy, dx * fy - dy * fx,
                length / 2. + o.r, width / 2. + o.r + 0.35, a.off,
            )
        {
            meeting = meeting.max(offset);
        }
        let mut lat = (o.x - here.x) * hy - (o.y - here.y) * hx;
        let mut lane_direction = [hx, hy];
        let mut along = (o.x - here.x) * hx + (o.y - here.y) * hy;
        let you =
            o.kind == ObstacleKind::Player && ov < 0.3 && a.controller.around.unwrap_or(0.) > 0.;
        let along1 = if you || (o.kind == ObstacleKind::Car
            && oc.is_some_and(|car| car.mode == CarMode::Loose))
        {
            straight
        } else {
            along0
        };
        if (o.kind == ObstacleKind::Car
            && oc.is_none_or(|c| c.mode != CarMode::Traffic || c.working)
            && ov < 0.3)
            || you
            || (o.kind == ObstacleKind::Piece && ov < 0.3)
        {
            if pieces < 0 {
                let box_info = prepare_lane(a, reach, work)?;
                pieces = box_info[0] as i64;
                box_bounds.copy_from_slice(&box_info[1..]);
                if pieces > 1 {
                    box_margin = width / 2.
                        + (if along0 > f64::NEG_INFINITY || straight > f64::NEG_INFINITY {
                            0.35_f64 + 3.2
                        } else {
                            0.
                        })
                        .max(0.1 + a.off.abs())
                        + 0.05;
                }
            }
            if pieces > 1 {
                let m = box_margin + o.r;
                if o.r <= 1.5
                    && (along < box_bounds[0] - m
                        || along > box_bounds[1] + m
                        || lat < box_bounds[2] - m
                        || lat > box_bounds[3] + m)
                {
                    continue;
                }
                let mut best = f64::INFINITY;
                let last = work.pieces.len() - 1;
                for (k, p) in work.pieces.iter().enumerate() {
                    let u = ((o.x - p[0]) * p[2] + (o.y - p[1]) * p[3]) / p[4];
                    let across = ((o.x - p[0]) * p[3] - (o.y - p[1]) * p[2]) / p[4];
                    let over = if k > 0 && u < 0. {
                        -u
                    } else if k < last && u > p[4] {
                        u - p[4]
                    } else {
                        0.
                    };
                    let ac = across.abs();
                    if over.abs().max(ac) >= best {
                        continue;
                    }
                    let d = if over == 0. {
                        ac
                    } else {
                        crate::interaction::distance(over, across)
                    };
                    if d >= best {
                        continue;
                    }
                    best = d;
                    lane_direction = [p[2] / p[4], p[3] / p[4]];
                    along = p[5]
                        + clamp(
                            u,
                            if k > 0 { 0. } else { f64::NEG_INFINITY },
                            if k < last { p[4] } else { f64::INFINITY },
                        );
                    lat = if over != 0. {
                        (if across == 0. { 1. } else { across.signum() }) * d
                    } else {
                        across
                    };
                }
            }
            let need = width / 2. + o.r + 0.35 + if you && o.car_key.is_none() { 0.4 } else { 0. };
            if along < along1
                && along > -(length / 2. + o.r + 0.5)
                && along < reach + o.r
                && lat.abs() < need + 3.2
            {
                let pass_key = o
                    .car_key
                    .map(PassKey::Car)
                    .or_else(|| o.piece_key.map(PassKey::Piece))
                    .or(if you { Some(PassKey::PlayerFoot) } else { None });
                let mut left_of = pass_key.and_then(|k| a.controller.sides.get(&k).copied());
                if left_of.is_none() {
                    let mut value = lat >= keep_left;
                    if you
                        && if value {
                            lat - need < -left
                        } else {
                            lat + need > right
                        }
                    {
                        value = !value;
                    }
                    if let Some(k) = pass_key {
                        a.controller.remember_side(g.budget(),k,value,work.limits.pass_keys)?;
                    }
                    left_of = Some(value);
                }
                if let Some(k) = pass_key {
                    work.seen.insert(k);
                }
                if you {
                    passing_you = true;
                }
                if migrated && a.bus.is_some() && o.kind == ObstacleKind::Car
                    && let Some(car) = oc.filter(|car| car.mode == CarMode::Loose)
                {
                    parked_corners.include(lane_direction, car.h, o.r, lat, need, left_of.unwrap());
                }
                if left_of.unwrap() {
                    hi = hi.min(lat - need);
                } else {
                    lo = lo.max(lat + need);
                }
            }
            let d = along
                - length / 2.
                - o.r
                - if oc.is_some_and(|o| o.bin_round && (o.h - c.h).cos() > 0.5) {
                    2.5
                } else {
                    0.
                };
            if along < 0. || along > reach + o.r || (lat - a.off).abs() >= width / 2. + o.r + 0.1 {
                continue;
            }
            if o.kind == ObstacleKind::Piece && d < nudge {
                nudge = d;
            }
            if along < along1 {
                if d < still_gap {
                    still_gap = d;
                    still = Some(o);
                }
            } else if d < gap
                && (a.ignore <= 0.
                    || you
                    || (oc.is_some_and(|c| c.working)
                        && o.car_key
                            .is_some_and(|k| cached_merge(a, other, &mut work.memo, k) > 0.)))
            {
                gap = d;
                blocker = Some(o);
            }
            continue;
        }
        let merge = o
            .car_key
            .map_or(0., |k| cached_merge(a, other, &mut work.memo, k));
        // The driver ahead on this same lane can pull away from a
        // stationary flank. Keep the queue order and every obstacle
        // outside that one checked body.
        if migrated && merge <= 0. && a.speed < 1. && vv < 0.04 * 0.04
            && o.kind == ObstacleKind::Car && (dx * dx + dy * dy) < 25.
            && oc.is_some_and(|car| car.mode == CarMode::Traffic)
            && let Some(b) = o.car_key.and_then(|k| other.agent(k))
            && edge.is_some() && current_id(a) == current_id(b)
            && a.route.station() > b.route.station()
            && super::rail_crossing::reposition::opening_side(c, &b.vehicle.car, [look.p.x, look.p.y])
        {
            target = target.min(0.65);
            continue;
        }
        // traffic.ts keeps passing order behind a stopped driver on
        // this edge, but not one waiting on a different approach.
        if merge > 0.
            && let Some(oc) = oc
            && (ov >= 0.3 || (edge.is_some()
                && other.agent(oc.key).is_some_and(|b| current_id(b) == current_id(a))))
        {
            let d = merge - length / 2. - oc.length / 2.;
            if d < gap {
                gap = d;
                blocker = Some(o);
            }
        }
        let ahead = dx * fx + dy * fy;
        if ahead < 0. || ahead > reach + o.r {
            continue;
        }
        if o.kind == ObstacleKind::Person && ahead < length / 2. - o.r {
            continue;
        }
        let side = dx * fy - dy * fx;
        let in_path = side.abs() < width / 2. + o.r + 0.25;
        if o.kind == ObstacleKind::Car
            && ov > 1.
            && (o.vx * fx + o.vy * fy) / ov < -0.5
            && lat < 0.5
            && lat > -6.
            && !a.route.head().raw().oneway
        {
            oncoming = true;
        }
        if let Some(o)=oc && o.mode==CarMode::Traffic && (o.h-c.h).cos() < -0.5 {
            if ahead<25. && side.abs()<4. && let Some(e)=edge && let Some(b)=other.agent(o.key)
                && narrow::slow(e,a.route.station(),width,b.vehicle.car.dimensions().width){meet_slow=true;}
            if a.controller.turns.claimed() && ov<0.3 && side.abs()>0.8{continue;}
        }
        if work.out.contains(&key)
            && oc.is_some_and(|o| o.mode == CarMode::Traffic && (o.h - c.h).cos() < -0.5)
            && side.abs() > width / 2. + o.r
        {
            continue;
        }
        if a.ignore > 0. && !matches!(o.kind, ObstacleKind::Person | ObstacleKind::Player) {
            let queue = matches!(o.kind,ObstacleKind::Tram|ObstacleKind::Stop)
                || oc.is_some_and(|car| {
                    car.mode == CarMode::Traffic
                        && (car.h - c.h).cos() > 0.5
                        && ahead > length / 2. - o.r
                });
            if !queue || !in_path || ahead - length / 2. - o.r > 2. {
                let driver = o.car_key.and_then(|k| other.agent(k));
                let on = driver.and_then(current_id);
                let current = current_id(a);
                let next = a
                    .route
                    .legs()
                    .iter()
                    .filter_map(|l| l.edge())
                    .find(|e| Some(e.raw().id.as_str()) != current)
                    .map(|e| e.raw().id.as_str());
                if (on.is_none() || (on != current && on != next)) && merge <= 0. {
                    continue;
                }
            }
        }
        if !in_path {
            if crate::interaction::distance(o.x - look.p.x, o.y - look.p.y)
                >= width / 2. + o.r + 0.4
            {
                continue;
            }
            // The speed preview follows the unshifted path. On a paired
            // street a bus can already be on the right-hand track, with
            // that preview still pointing into a tram on the left. Demand
            // clearance on the current heading and the actual running line.
            if migrated && o.kind == ObstacleKind::Tram && side < 0. && running_line > 0.
                && !crossing_brake && turn_of(here.ang, look.p.ang).abs() < 0.2
            {
                let actual = (c.x - here.x) * hy - (c.y - here.y) * hx;
                let pass = actual.min(running_line).min(right).min(hi);
                let left = (o.y - look.p.y) * look.p.ang.cos() - (o.x - look.p.x) * look.p.ang.sin();
                if pass > 0. && left + pass >= width / 2. + o.r + 0.4 {
                    continue;
                }
            }
            // On a tight bend the route preview is measured from the
            // rear axle. It can still cover a waiting car beside the
            // middle of the bus. At walking pace use the actual front
            // axle to decide whether that circle is still in front.
            // Keep the full lane test and the merge priority above.
            if physical_bus && a.speed < 1.5 && vv < 0.1 * 0.1
                && o.kind == ObstacleKind::Car
                && oc.is_some_and(|car| car.mode == CarMode::Traffic)
                && let Some(bus) = c.four_wheel().filter(|v| v.class == FourWheelClass::Bus)
                && ahead + o.r < bus.axles.front
                && side.abs() > width / 2. + o.r + 0.35
            {
                target = target.min(0.9);
                continue;
            }
        }
        if o.kind == ObstacleKind::Car && ov > 1. {
            let cos = (o.vx * fx + o.vy * fy) / ov;
            if cos < -0.5
                && side.abs() > 0.8
                && !(o.car_key.is_some_and(|k| work.out.contains(&k)) && in_path)
                && merge <= 0.
            {
                continue;
            }
            if cos.abs() < 0.6 && side < -0.5 && ahead > length && merge <= 0. {
                continue;
            }
        }
        let d = ahead
            - length / 2.
            - o.r
            - if oc.is_some_and(|o| o.bin_round && (o.h - c.h).cos() > 0.5) {
                2.5
            } else {
                0.
            };
        if d < gap {
            gap = d;
            blocker = Some(o);
        }
    }
    // Before braking to rest behind another driver, make use of
    // surveyed room beside parallel rails. Parked cars and the normal
    // lateral limit take priority over the suggested offset.
    if migrated && a.kerb.is_none() && a.bus.is_none() && c.four_wheel().is_some()
        && edge.is_some_and(|e| !e.raw().oneway) && right >= 0.6
        && queue_ahead
        && let SignalProvider::Street { rail_aim, .. } = &inputs.signals
        && let Some(offset) = rail_aim(a,[here.x,here.y],[hx,hy],right)
    {
        meeting = meeting.max(offset);
    }
    a.controller.sides.retain(|k, _| work.seen.contains(k));
    let mut want = clamp(nominal, lo, hi);
    let room = lo <= hi && want >= (-left).min(nominal) && want <= right.max(nominal);
    if !room || a.kerb.is_some() || (want < a.off - 0.05 && a.off > -0.3 && oncoming) {
        want = if a.kerb.is_some(){0.}else{a.off};
    }
    if room && a.kerb.is_none() && meeting > want {
        want = want.max(meeting.min(right).min(hi));
    }
    let (mut behind, mut facing, mut in_lane, mut crossing, mut to_left, mut near_siren) = (
        f64::INFINITY,
        f64::INFINITY,
        false,
        f64::INFINITY,
        false,
        false,
    );
    for q in inputs.emergencies {
        let c = &a.vehicle.car;
        if q.key == Some(key) || apart(q.gz, a.vehicle.support.height) {
            continue;
        }
        let dx = c.x - q.x;
        let dy = c.y - q.y;
        if dx * dx + dy * dy > 90. * 90. {
            continue;
        }
        near_siren = true;
        let qx = q.h.cos();
        let qy = q.h.sin();
        let cos = qx * fx + qy * fy;
        let qv = crate::interaction::distance(q.vx, q.vy);
        if cos > 0.6 {
            if qv < 1.5 {
                continue;
            }
            let along = dx * qx + dy * qy;
            let lat = dx * qy - dy * qx;
            if along > 1. && along < 70. && lat.abs() < 6. && along < behind {
                behind = along;
                to_left = edge.is_some_and(|e| e.raw().oneway) && lat < -0.4;
            }
        } else if cos < -0.6 {
            let ahead = -(dx * fx + dy * fy);
            let lat = -(dx * fy - dy * fx);
            if ahead > 0. && ahead < 60. && lat.abs() < 7. {
                facing = facing.min(ahead);
                if lat.abs() < width / 2. + 1.4 && qv > 1.5 {
                    in_lane = true;
                }
            }
        } else {
            for i in 0..=8 {
                let t = i as f64 * 0.5;
                if t > 0. && qv < 2. {
                    break;
                }
                let ex = q.x + q.vx * t - c.x;
                let ey = q.y + q.vy * t - c.y;
                let ahead = ex * fx + ey * fy;
                let lat = ex * fy - ey * fx;
                if ahead > 0. && ahead < 28. && lat.abs() < 4.5 {
                    crossing = crossing.min(ahead);
                    break;
                }
            }
        }
    }
    if near_siren {
        a.controller.heard = Some(a.controller.heard.unwrap_or(0.) + dt);
    } else if a.controller.heard.unwrap_or(0.) != 0. {
        a.controller.heard = Some((a.controller.heard.unwrap() - dt * 0.5).max(0.));
    }
    if a.notice.is_none() {
        a.notice = Some(0.4 + sample(r)? * sample(r)? * 1.8);
    }
    let hearing = a.controller.heard.unwrap_or(0.) >= a.notice.unwrap();
    if hearing && behind < f64::INFINITY {
        if room && a.kerb.is_none() {
            want = clamp(if to_left { -left } else { right }, lo, hi);
        }
        let by = edge.map_or(f64::INFINITY, |_| {
            if to_left {
                cw / 2. - rel - want - width / 2.
            } else {
                cw / 2. + rel + want - width / 2.
            }
        });
        if room && a.kerb.is_none() && by > 2.8 {
            let over = (want - a.off).abs() < 0.35;
            target = target.min(if behind < 30. {
                if over { 0. } else { 1.5 }
            } else {
                5.
            });
        } else {
            target = target.min(8.);
        }
    }
    if hearing && facing < f64::INFINITY {
        if room && a.kerb.is_none() && edge.is_some_and(|e| !e.raw().oneway) {
            want = clamp(right, lo, hi);
        }
        target = target.min(if in_lane && facing < 35. {
            (8. * (facing - length / 2. - 8.).max(0.)).sqrt()
        } else if facing < 40. {
            3.
        } else {
            7.
        });
    }
    if hearing && crossing < f64::INFINITY {
        target = target.min((8. * (crossing - length / 2. - 4.).max(0.)).sqrt());
    }
    if !room && still.is_some() && still_gap < gap {
        gap = still_gap;
        blocker = still;
    }
    let before_obstacle = target;
    if blocker.is_some() {
        let approach = if app { (gap - 0.8) * 1.3 } else { (gap - 1.5) * 0.9 };
        target = target.min(approach.max(0.));
    }
    let after_obstacle = target;
    if a.ignore > 0. && nudge < 4. {
        target = target.min(1.2);
    }
    if room && still.is_some() {
        target = target.min(2.5).min(((still_gap - 0.4) * 1.5).max(0.));
    }
    if want.abs() > 0.3 || a.off.abs() > 0.3 {
        target = target.min(6.);
    }
    if let Some(kerb)=a.kerb{target=target.min(if kerb.left>kerb.merge{2.2}else{4.});}
    if let Some(w)=&a.refuse{if w.active{target=target.min(crate::refuse::CRAWL);}
        if let Some((edge,s))=&w.stop{target=target.min((6.*(a.route.to(edge,*s)-0.3).max(0.)).sqrt());}}
    if let Some(run)=&mut a.bus{
        let stop=run.stop_control(c.x,c.y,length,if migrated{c.speed()}else{a.speed},dt,r)?;
        if let Some(max)=stop.target{target=target.min(max);}
        if let Some(open)=stop.doors{a.vehicle.car.passenger_doors(open);}
    }
    let after_passing = target;
    let mut rail_entry=None;
    let light = match &mut inputs.signals {
        SignalProvider::Absent => None,
        SignalProvider::Query(_) if app => return Err(NetworkError::Invalid("taxi driver signal policy")),
        SignalProvider::Query(query) => Some(query(&a.route, length / 2., a.speed)?),
        SignalProvider::Driver(query) => Some(query(&a.route, length / 2., a.speed, app)?),
        SignalProvider::Street{lights,rail_queue:check,..}=>{
            let light=match lights {
                Some(query)=>Some(query(&a.route,length/2.,a.speed,app)?),
                None=>None,
            };
            if a.kerb.is_none() {
                let gate = check(a, light)?;
                let support = &a.vehicle.support;
                let level = support.level.or(support.road_level).unwrap_or(0);
                let entry = a.controller.crossing.at_gate(gate, key, &a.vehicle.car, level, dt);
                rail_entry = entry::with_hold(entry, blocked_turn).or_else(|| {
                    work.committed.iter().filter_map(|&(k, position)| {
                        other.agent(k)?.controller.crossing.yield_line(a, position)
                    }).reduce(f64::min).map(entry::Entry::Occupied)
                });
            }
            light
        }
    };
    let mut held = match light {
        None => false,
        Some(light) => {
            if light.distance.is_nan() || light.distance == f64::NEG_INFINITY {
                return Err(NetworkError::Invalid("traffic signal distance"));
            }
            if light.distance < f64::INFINITY {
                target = target.min((6. * (light.distance - 0.3).max(0.)).sqrt());
            }
            light.held
        }
    };
    a.controller.turns.signal=held;
    let after_signal = target;
    if awaiting_exit {
        // Keep the junction trim free until the driver knows the next lane.
        let room = (a.route.legs()[0].end() - a.route.station() - 7.).max(0.);
        target = target.min((5. * room).sqrt()).min(room);
        held = true;
    }
    let narrow_limit=narrow::decide(a,g,other,work,dt,inputs,r,hearing && behind<f64::INFINITY,light.map_or(f64::INFINITY,|l|l.distance))?;
    if let Some(max)=narrow_limit {
        held=true;target=target.min(max);
    }
    let set_back = a.controller.crossing.set_back(
        migrated && !held && !app && a.speed < 0.15
            && matches!(rail_entry, Some(entry::Entry::NoseAcross))
            && entry::can_withdraw(&a.vehicle.car, &a.route),
        dt,
    );
    let rail_queue = rail_entry.and_then(|gate| {
        // A red light, a tram or an obstruction keeps its priority.
        // A driver who cannot proceed should not tie up another approach.
        if matches!(gate, entry::Entry::Open { .. }) && (held || crossing_brake || target < 0.3) {
            return None;
        }
        a.controller.crossing.wait(gate, key, work.tick, a.speed, width,
            other.before.iter().chain(other.after).map(|o| &o.controller.crossing))
    });
    if let Some(line)=rail_queue {
        if !line.is_finite() || line<0. {
            return Err(NetworkError::Invalid("traffic rail queue distance"));
        }
        // Approach the edge under service braking. Preserve the real
        // signal above and keep the normal obstacle and contact decisions.
        let room=(line-0.8).max(0.);
        target=target.min((5.*room).sqrt()).min(room*1.1);
        held=true;
    }
    if meet_slow {target=target.min(3.25);}
    if let Some(order) = &a.controller.taxi {
        target = target.min((6. * (order.stop.left(&a.route) - 0.3).max(0.)).sqrt());
    }
    a.controller.for_tram = if target < 0.3 && blocker.is_some_and(|o| o.kind == ObstacleKind::Tram)
    {
        blocker.map(|o| [o.x, o.y])
    } else {
        None
    };
    if target < 0.3 && blocker.is_some() {
        a.stuck += dt;
    } else {
        a.stuck = (a.stuck - dt * 2.).max(0.);
    }
    if a.stuck > (if app { 1.5 } else { 3.5 }) {
        a.ignore = 1.5;
        a.stuck = 0.;
    }
    a.jam = if target < 0.3 && ((blocker.is_some() && !held)||(a.controller.turns.waiting()&&a.speed<0.3)) {
        a.jam + dt
    } else {
        0.
    };
    a.ignore = (a.ignore - dt).max(0.);
    let front = blocker.and_then(|o| o.car_key).and_then(|k| other.agent(k));
    a.controller.turns.behind=front.map(|f|CarKey(f.vehicle.id().encoded()));
    // A crossing driver who has come to a stop for another vehicle
    // must let that vehicle clear the exit. Use the actual following
    // brake here, before any signal, tram or reservation limits.
    let stopped_for = a.controller.turns.behind.filter(|_| {
        a.speed < 0.3 && a.vehicle.car.speed() < 0.3
            && before_obstacle >= 0.3 && after_obstacle < 0.3
    });
    a.controller.crossing.stopped_for(stopped_for);
    let first = blocker.is_some_and(|o| o.kind == ObstacleKind::Player);
    if target < 0.3
        && a.speed < 0.3
        && (first || front.is_some_and(|f| f.controller.wait.unwrap_or(0.) != 0.))
        && !held
        && !hearing
    {
        a.controller.wait = Some(a.controller.wait.unwrap_or(0.) + dt);
        if a.controller.beep.is_none() {
            a.controller.beep = Some(if first {
                3.5
            } else if sample(r)? < 0.35 {
                f64::INFINITY
            } else {
                4.5 + sample(r)? * 5.
            });
        }
        if a.controller.wait.unwrap() >= a.controller.beep.unwrap() {
            let n = a
                .controller
                .honks
                .unwrap_or(0)
                .checked_add(1)
                .filter(|n| *n <= 9_007_199_254_740_991)
                .ok_or(NetworkError::Limit("traffic honk count"))?;
            a.controller.honks = Some(n);
            work.event(TrafficEvent::Honk {
                actor: a.vehicle.id(),
                long: n % 3 == 0,
            })?;
            a.controller.beep = Some(
                a.controller.wait.unwrap()
                    + if n % 3 == 0 { 2.5 } else { 0.8 }
                    + sample(r)? * if first { 1.2 } else { 3.5 },
            );
        }
        let patience = if app { 2.5 } else { 5. + (a.cruise - 0.9) * 16. };
        if first && a.controller.wait.unwrap() > patience {
            a.controller.around = Some(8.);
        }
    } else if a.controller.wait.unwrap_or(0.) != 0. {
        a.controller.wait = None;
        a.controller.beep = None;
        a.controller.honks = None;
    }
    if a.controller.around.unwrap_or(0.) != 0. {
        a.controller.around = Some(if passing_you {
            (a.controller.around.unwrap() - dt).max(1.)
        } else {
            (a.controller.around.unwrap() - dt).max(0.)
        });
    }
    if let Some(around) = front.and_then(|f| f.controller.around).filter(|v| *v != 0.) {
        a.controller.around = Some(a.controller.around.unwrap_or(0.).max((around + 3.).min(8.)));
    }
    let mut retreat = 0.;
    if set_back {
        // Never reverse through the previous junction. Keep the queue
        // hold throughout, including when a follower removes the gap.
        let back = (0.55 * dt).min(a.route.station() - a.route.legs()[0].start());
        if back > 0.001 && work.obstacles.values.iter().all(|o| {
            o.car_key == Some(key) || apart(o.z, a.vehicle.support.height)
                || !entry::rear_blocked(&a.vehicle.car, back, o)
        }) {
            retreat = back;
            want = a.off;
        }
    } else if a.vehicle.car.two_wheel().is_none()
        && still.is_some_and(|o| o.kind == ObstacleKind::Player)
        && still_gap < 3.2
        && (want - a.off).abs() > 0.3
        && a.off.abs() < 0.05
        && a.speed < 0.3
        && !held
    {
        let back = (1.2 * dt)
            .min(3.2 - still_gap)
            .min(a.route.station() - a.route.legs()[0].start());
        if back > 0.001 {
            let tail = a.vehicle.collision_offsets().next().unwrap();
            retreat = back;
            for o in &work.obstacles.values {
                if o.car_key == Some(key) || apart(o.z, a.vehicle.support.height) {
                    continue;
                }
                let dx = o.x - a.vehicle.car.x;
                let dy = o.y - a.vehicle.car.y;
                let along = dx * fx + dy * fy;
                let side = dx * fy - dy * fx;
                let rad = a.vehicle.collision_radius() + o.r + 0.55;
                if along < tail
                    && side.abs() < rad
                    && tail - along < back + (rad * rad - side * side).sqrt()
                {
                    retreat = 0.;
                    break;
                }
            }
        }
        if retreat != 0. || still_gap < 1.9 {
            want = a.off;
            target = 0.;
        }
    }
    let before_physical = target;
    let heavy_reference = external_motion::heavy_reference(&a.vehicle.car);
    let heavy = heavy_reference.is_some();
    if migrated && retreat==0.
        && let Some(o)=blocker
        && (a.controller.taxi.is_some() || (!heavy && a.vehicle.car.four_wheel().is_some()
            && matches!(o.kind, ObstacleKind::Car | ObstacleKind::Player))) {
        // Keep Source's obstacle selection, signal, passing and honk decisions.
        // Translate its forward request to the physical chassis's braking range.
        target=target.min(external_motion::physical_approach(gap,o.vx*fx+o.vy*fy,if app{0.8}else{1.5}));
    }
    if crossing_brake && retreat == 0. {
        target = 0.;
    }
    if let Some(observe) = observe {
        observe(a, SpeedDecision {
            blocker, still, gap, still_gap, room, before_obstacle, after_obstacle,
            after_passing, signal_distance: light.map(|l| l.distance), after_signal,
            narrow_limit, before_physical, target, crossing_brake, rail_queue,
        });
    }
    let acc = if target > a.speed {if heavy{1.2}else{3.}} else { 9. };
    let braking=target < a.speed - 0.4 || (a.speed < 0.3 && target < 0.3);
    if !migrated{a.vehicle.car.braking=braking;}
    a.speed += clamp(target - a.speed, -acc * dt, acc * dt);
    let ds=if birth_step {0.}else if migrated {external_motion::actual_progress(a,work.limits.lane_pieces)?}else if retreat != 0. {-retreat}else{a.speed*dt};
    let mut choice=RouteChoice{random:r,pick:None};
    let p=if let Some(bus)=&mut a.bus{
        let scratch=work.bus_detour.as_mut().ok_or(NetworkError::Invalid("bus route work not prepared"))?;
        a.route.advance_with_checked_pick(g,ds,&mut choice,&mut |e,opts|bus.pick(g,e,opts,scratch))?
    }else if a.refuse.is_some(){super::refuse::advance(&mut a.route,g,ds,choice.random)?
    }else if matches!(a.vehicle.car.kind(),VehicleKind::FourWheel(FourWheelClass::Truck|FourWheelClass::Artic)){
        super::lorry::advance(&mut a.route,g,ds,choice.random)?
    }else{a.route.advance(g,ds,&mut choice)?};
    if a.route.ended()
        || heavy
            && !matches!(
                a.vehicle.car.kind(),
                VehicleKind::FourWheel(
                    FourWheelClass::Bus | FourWheelClass::Minibus | FourWheelClass::Garbage
                )
            )
            && !lorry_road(a.route.head())
    {
        a.controller.gone = true;
        return Ok(());
    }
    let c = &mut a.vehicle.car;
    let prev_x = c.x;
    let prev_y = c.y;
    let mut x=p.x;let mut y=p.y;
    let mut ang = p.ang;
    let mut centre_s=a.route.station();
    if let Some(reference) = heavy_reference {
        (x, y, ang) = heavy_centre(&a.route, p, reference);
        centre_s = (centre_s + reference.centre_offset).min(a.route.legs()[0].end());
    }

    if let Some(kerb)=&mut a.kerb {
        kerb.left-=if migrated{ds.max(0.)}else{a.speed*dt};let t=clamp(kerb.left/kerb.merge,0.,1.);let f=t*t*(3.-2.*t);
        x+=p.ang.sin()*kerb.off*f;y-=p.ang.cos()*kerb.off*f;
        ang+=(kerb.off*6.*t*(1.-t)/kerb.merge).atan();
        if kerb.left<=0.{a.kerb=None;}
    }
    let top = clamp(a.speed * 0.5, 0.3, 1.6);
    let wish = clamp((want - a.off) * 1.5, -top, top);
    let v = a.off_v.unwrap_or(0.) + clamp(wish - a.off_v.unwrap_or(0.), -2.5 * dt, 2.5 * dt);
    a.off_v = Some(v);
    a.off += v * dt;
    if (a.off-nominal).abs()<0.1{a.controller.turns.passing=false;}else if room && (lo>nominal || hi<nominal){a.controller.turns.passing=true;}
    if a.off != 0. {
        if !handoff_enabled {
            x += p.ang.sin() * a.off;
            y -= p.ang.cos() * a.off;
        } else if !migrated && !birth_step {
            // Moving a lateral offset with a single segment normal
            // teleports the car at every change of tangent. R2 can
            // inherit that displacement as a violent reverse velocity.
            // Integrate the right normal over the next stretch of lane.
            // Dividing the chord by the distance along the route keeps
            // this continuous even on a hairpin. With span >= 2*|off|
            // the turn alone costs at most half the forward progress.
            let span = width.max(2. * a.off.abs());
            let ahead = a.route.lookahead(span).p;
            x += (ahead.y - p.y) * (a.off / span);
            y -= (ahead.x - p.x) * (a.off / span);
        }
        ang -= v.atan2(a.speed.max(1.5));
    }
    if migrated || birth_step {
        // Only a rear-clearance decision authorizes backing.
        // Keep its route cursor at the actual readback, and preview behind on
        // this same leg rather than steering towards a forward-only target.
        let preview = if retreat > 0. {
            -(a.route.station() - a.route.legs()[0].start()).clamp(0., 2.)
        } else {
            2. + a.speed * 0.4
        } + heavy_reference.map_or(0., |r| r.centre_offset);
        // A 12 m bus can reach a bend with its front axle already past
        // the short stop-and-go preview. Steer into the connector before
        // the outside front corner reaches the opposite kerb. Keep the
        // rear route reference, stop line and signed speed request intact.
        let preview = if migrated && retreat == 0. && a.bus.is_some() && a.kerb.is_none()
            && let Some(bus) = c.four_wheel().filter(|v| v.class == FourWheelClass::Bus)
            && let Some(reference) = heavy_reference
        {
            let overhang = (length * 0.5 - bus.axles.front).max(0.);
            let front = preview + length * 0.5;
            if let Some(sight) = bus_left_preview(&a.route, p.ang, front, a.speed, reference) {
                sight
            } else if wide_bus_exit(a.route.head()) && turn_of(c.h, p.ang) > 0.10
                && a.route.station() - a.route.legs()[0].start() < length
            {
                // A rear projection on the exit does not mean the whole
                // bus has straightened. Retain the longer sight line
                // until the chassis catches up with the lane direction.
                let lag = turn_of(c.h, p.ang);
                preview + length * 0.75 * clamp((lag - 0.10) / 0.42, 0., 1.)
            } else if a.route.legs()[0].edge().is_some_and(|e| e.two_way() && e.width() <= 8.)
                && turn_of(c.h, p.ang) > 0.16
            {
                // The rear reference can reach a narrow exit while the
                // bus is still straightening after a left turn. Keep the
                // target at least as far as the front of the route chord.
                preview.max(reference.wheelbase)
            } else {
                let turn = turn_of(p.ang, a.route.lookahead(preview + overhang).p.ang).abs();
                preview + overhang * clamp((turn - 0.18) / 0.42, 0., 1.)
            }
        } else {
            preview
        };
        // On a sharp left the outside front corner of a collection
        // truck reaches the turn well before its rear reference. Aim
        // through the short approach even while crossing a prior link.
        let preview = if migrated && retreat == 0. && a.refuse.is_some() && a.kerb.is_none()
            && let Some(v) = c.four_wheel().filter(|v| v.class == FourWheelClass::Garbage)
            && let Some(reference) = heavy_reference
        {
            let sight = preview + 2. * reference.centre_offset + v.axles.front;
            if sharp_left_exit(&a.route, sight).is_some()
                && (a.route.legs()[0].turn().is_some_and(|t| t > 1.1)
                    || turn_of(p.ang, a.route.lookahead(sight).p.ang) > 0.08)
            {
                sight
            } else {
                preview
            }
        } else {
            preview
        };
        let preview = if rider_bend { preview.max(4.5) } else { preview };
        let ahead = a.route.lookahead(preview).p;
        // Oncoming coaches can close the gap before the lateral slew
        // reaches even half the required clearance. Aim at the bounded
        // pass offset now. Wheel angle, grip and inertia still determine
        // the path, and the Source lateral state continues to slew.
        let aim = if meeting.is_finite() && room && a.kerb.is_none()
            && retreat == 0. && !held && want > a.off
        {
            a.off.max(want.min(meeting).min(right).min(hi))
        } else {
            a.off
        };
        let aim = if migrated && a.bus.is_some() && room && a.kerb.is_none() && !held && retreat == 0.
            && !meeting.is_finite() && !near_siren && !passing_you
        {
            parked_corners.aim(aim, lo.max(-left), hi.min(right), oncoming)
        } else {
            aim
        };
        a.controller.motion_intent = Some(MotionIntent {
            target: [ahead.x + ahead.ang.sin() * aim, ahead.y - ahead.ang.cos() * aim],
            heading: ang,
            speed: if retreat > 0. { -(retreat / dt).min(1.2) } else { a.speed },
            braking,
        });
    }
    if !migrated && !birth_step{c.x=x;c.y=y;c.h += turn_of(c.h, ang) * (dt * 10.).min(1.);
    c.vx = (c.x - prev_x) / dt.max(1e-4);
    c.vy = (c.y - prev_y) / dt.max(1e-4);
    c.w = 0.;}
    let on = a.route.legs()[0].edge();
    let next_leg = a.route.legs().get(1);
    let next = on.or_else(|| next_leg.and_then(|l| l.edge()));
    let named = next.and_then(|e| {
        level_on_lane(
            e,
            if on.is_some() {
                centre_s
            } else {
                next_leg.unwrap().start()
            },
        )
    });
    // Authored route/support level is still Source policy, not a pose mover.
    a.vehicle.support.road_level = if a.kerb.is_none() && (on.is_some() || named == a.vehicle.support.road_level) {
        named
    } else {
        None
    };
    a.vehicle.support.grounded = a.kerb.is_some() || next
        .is_some_and(|e| named.map_or(!e.raw().bridge && !e.raw().tunnel, |n| n == 0))
        && (on.is_some() || a.vehicle.support.grounded);
    // Sharp connectors now include the Source turning circle. Taxis use
    // the same route lookahead and physical steering as other drivers.
    // Clear only after the Source brain, route policy and next intent finish.
    // A held/error attempt cannot silently consume this birth obligation.
    if birth_step { a.police_birth_step=false;if let Some(collection)=a.refuse.as_mut(){collection.birth_step=false;} }
    Ok(())
}
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "controller/heavy_tests.rs"]
mod heavy_tests;
