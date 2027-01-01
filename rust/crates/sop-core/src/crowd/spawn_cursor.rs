//! One actual Source spawnAt, suspended before missing geometry queries.
//! Selection/constructor draws are consumed once; there is no speculative
//! population, replacement mover, or published person before normal admission.
use super::*;
type Adjacency = Vec<(Arc<WalkEdge>, bool)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpawnProgress {
    Ready,
    Support([[f64; 2]; 2]),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Nearest,
    Anywhere,
    Reuse,
    Construct,
    PlaceIndoor,
    Adjacent,
    PlaceAnywhere,
    Position,
    Complete,
}
pub struct SpawnAtCursor {
    request: ejection::SpawnAt,
    topology: Option<Arc<PopulationTopology>>,
    mode: Mode,
    phase: Phase,
    spot: Option<Spot>,
    person: Option<Person>,
    reuse: Option<(CityActorId,PoseRevision)>,
    loops: usize,
    adjacent: usize,
    origin: usize,
    serial: u64,
    clock: f64,
    work: usize,
    // Same indexed/adjacent ordering at the actual callback. Streamed support
    // may arrive while held; it cannot change this already-started selection.
    indexed: Vec<Arc<WalkEdge>>,
    exits: Vec<[Adjacency; 2]>,
    bytes: usize,
    _memory: crate::network::GraphMemory,
}
#[derive(Clone, Copy)]
enum Mode {
    Callback,
    Add,
    Relocate(CityActorId),
}
enum Selection {
    Snapshot,
    Shared(Arc<PopulationTopology>),
    // Used only by place_ambient_spot, whose cursor cannot escape its call.
    Live,
}
impl SpawnAtCursor {
    /// Read only the choice already held by this cursor. In Adjacent the
    /// person still owns the rejected edge until the candidate is accepted.
    pub fn support_choice(&self) -> Option<(&'static str, &WalkEdge, f64, usize)> {
        let (phase, edge, station) = match self.phase {
            Phase::Anywhere => {
                let s = self.spot.as_ref()?;
                ("anywhere", &s.edge, s.station)
            }
            Phase::Adjacent => {
                let p = self.person.as_ref()?;
                let end = usize::from(p.station > p.edge.path().length() / 2.);
                let (e, forward) = self.exits().get(self.origin)?[end].get(self.adjacent)?;
                ("adjacent", e, if *forward { 0. } else { e.path().length() })
            }
            Phase::PlaceIndoor | Phase::PlaceAnywhere | Phase::Position => {
                let p = self.person.as_ref()?;
                let label = match self.phase {
                    Phase::PlaceIndoor => "indoor",
                    Phase::PlaceAnywhere => "retry",
                    _ => "position",
                };
                (label, &p.edge, p.station)
            }
            _ => return None,
        };
        Some((phase, edge.as_ref(), station, self.loops))
    }

    /// Borrow the exact weighted fallback domain of a relocation, including
    /// after a support yield. A live graph may already have changed by then.
    pub fn relocation_domain(&self) -> Option<(CityActorId, &[Arc<WalkEdge>])> {
        let Mode::Relocate(id) = self.mode else { return None };
        Some((id, self.indexed()))
    }

    fn indexed(&self) -> &[Arc<WalkEdge>] { self.topology.as_ref().map_or(&self.indexed, |t| &t.indexed) }
    fn exits(&self) -> &[[Adjacency; 2]] { self.topology.as_ref().map_or(&self.exits, |t| &t.exits) }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.bytes
    }
    pub fn work(&self) -> usize {
        self.work
    }
    pub fn complete(&self) -> bool {
        self.phase == Phase::Complete
    }
}
/// One uninterrupted scatter advance. The borrow prevents changes to
/// adjacency until the caller yields. A held cursor keeps its own Arc.
pub struct ScatterBatch<'a> {
    graph: &'a WalkGraph,
    initial: Option<&'a Arc<PopulationTopology>>,
    topology: Option<Arc<PopulationTopology>>,
}
impl<'a> ScatterBatch<'a> {
    pub fn new(graph: &'a WalkGraph) -> Self {
        Self { graph, initial: None, topology: None }
    }

    /// Reuse the paid loadNow topology for the first placement only. The
    /// immutable graph borrow prevents retirement during this advance.
    /// Check every resumed batch and use normal live selection for an
    /// unowned, retired or unordered cohort.
    pub fn initial(graph: &'a WalkGraph, topology: &'a Arc<PopulationTopology>) -> Self {
        let edges = &topology.indexed;
        let mut batch = Self::new(graph);
        if topology.owns(graph) && edges.iter().all(|edge| edge.refs() > 0)
            && edges.windows(2).all(|pair| pair[0].serial().0 < pair[1].serial().0)
        {
            batch.initial = Some(topology);
        }
        batch
    }

    pub fn begin(&mut self, crowd: &Crowd, actor: Option<CityActorId>, spot: Spot) -> Result<SpawnAtCursor, Error> {
        // A sampler can include a street outside the initial cohort. Never
        // discard its choice or substitute an unowned street.
        if let Some(t) = self.initial
            && let Ok(i) = t.indexed.binary_search_by_key(&spot.edge.serial().0, |e| e.serial().0)
            && Arc::ptr_eq(&t.indexed[i], &spot.edge)
        {
            return crowd.scatter_cursor(self.graph, actor, spot, Selection::Shared(Arc::clone(t)));
        }
        if self.topology.as_ref().is_none_or(|t| t.indexed.len() != crowd.indexed.len()
            || !t.indexed.iter().zip(&crowd.indexed).all(|(a, b)| Arc::ptr_eq(a, b))) {
            if crowd.indexed.is_empty() || crowd.graph_anchor.as_ref().is_none_or(|e| !self.graph.owns_edge(e)) {
                return Err(Error::Invalid("scatter batch graph owner"));
            }
            self.topology = Some(PopulationTopology::capture(self.graph, &crowd.indexed, None)?);
        }
        let t = self.topology.as_ref().expect("checked scatter topology");
        crowd.scatter_cursor(self.graph, actor, spot, Selection::Shared(Arc::clone(t)))
    }
}
impl Crowd {
    pub fn prepared_spawn_at_matches(
        &self,
        point: [f64; 2],
        rider: Option<crate::driving::cycle::RiderLook>,
    ) -> bool {
        self.pending.is_some() && self.pending_spawn == Some(ejection::SpawnAt { point, rider })
    }
    pub fn begin_spawn_at_cursor(
        &self,
        graph: &WalkGraph,
        point: [f64; 2],
        rider: Option<crate::driving::cycle::RiderLook>,
    ) -> Result<SpawnAtCursor, Error> {
        self.begin_cursor(graph, point, rider, Mode::Callback)
    }
    /// Exact Crowd.add() without an explicit spot: original length-weighted
    /// anywhere/indoor attempts precede constructor draws and ordinary place.
    pub fn begin_population_constructor(&self, graph: &WalkGraph) -> Result<SpawnAtCursor, Error> {
        let mut c = self.begin_cursor(graph, [0.; 2], None, Mode::Add)?;
        c.phase = Phase::Anywhere;
        Ok(c)
    }
    pub fn begin_population_constructor_with_topology(&self, graph: &WalkGraph, topology: &Arc<PopulationTopology>) -> Result<SpawnAtCursor, Error> {
        if !topology.owns(graph) { return Err(Error::Invalid("Source World constructor owner")); }
        let mut c = self.begin_cursor_shared(graph, [0.; 2], None, Mode::Add, Selection::Shared(topology.clone()))?;
        c.phase = Phase::Anywhere;
        Ok(c)
    }
    /// Explicit-spot Crowd.add used by Source scatterPeople's birth loop.
    pub fn begin_population_add(&self, graph: &WalkGraph, spot: Spot) -> Result<SpawnAtCursor, Error> {
        self.scatter_cursor(graph, None, spot, Selection::Snapshot)
    }
    /// Scatter moves the same actor/Look/serial and does not run its constructor.
    pub fn begin_population_relocate(&self, graph: &WalkGraph, id: CityActorId, spot: Spot) -> Result<SpawnAtCursor, Error> {
        self.scatter_cursor(graph, Some(id), spot, Selection::Snapshot)
    }
    fn scatter_cursor(&self, graph: &WalkGraph, actor: Option<CityActorId>, spot: Spot,
        selection: Selection) -> Result<SpawnAtCursor, Error> {
        self.validate_population_spot(graph, &spot)?;
        let mode = actor.map_or(Mode::Add, Mode::Relocate);
        let mut c = self.begin_cursor_shared(graph, [0.; 2], None, mode, selection)?;
        let Some(id) = actor else {
            c.spot = Some(spot);
            c.phase = Phase::Construct;
            return Ok(c);
        };
        let mut p = self.people.iter().find(|p| p.id() == id)
            .ok_or(Error::Invalid("Source scatter full-ID owner"))?.data.clone();
        p.edge = spot.edge;
        p.journey = Default::default();
        p.station = spot.station;
        p.state = State::Walk;
        p.vx = 0.;
        p.vy = 0.;
        c.person = Some(p);
        c.phase = Phase::PlaceIndoor;
        Ok(c)
    }
    fn validate_population_spot(&self, graph: &WalkGraph, spot: &Spot) -> Result<(), Error> {
        if !graph.owns_edge(&spot.edge) || !spot.station.is_finite()
            || !(0. ..=spot.edge.path().length()).contains(&spot.station) {
            return Err(Error::Invalid("Source scatter spot owner/station"));
        }
        Ok(())
    }
    fn begin_cursor(
        &self,
        graph: &WalkGraph,
        point: [f64; 2],
        rider: Option<crate::driving::cycle::RiderLook>,
        mode: Mode,
    ) -> Result<SpawnAtCursor, Error> {
        self.begin_cursor_shared(graph, point, rider, mode, Selection::Snapshot)
    }
    fn begin_cursor_shared(&self, graph: &WalkGraph, point: [f64; 2],
        rider: Option<crate::driving::cycle::RiderLook>, mode: Mode,
        selection: Selection) -> Result<SpawnAtCursor, Error> {
        if self.fault.is_some()
            || self.pending.is_some()
            || self.available() == 0 && !self.source_reuses() && !matches!(mode, Mode::Relocate(_))
            || self.indexed.is_empty()
            || !point.into_iter().all(|v| v.is_finite() && v.abs() < 1e8)
            || self
                .graph_anchor
                .as_ref()
                .is_none_or(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("actual spawn cursor phase/owner"));
        }
        let (indexed, exits, bytes, memory) = if !matches!(selection, Selection::Snapshot) {
            (Vec::new(), Vec::new(), 0, self.graph_budget.reserve_memory(0)?)
        } else {
        let links = self
            .indexed
            .iter()
            .map(|e| graph.adjacent(&e.raw().u).len() + graph.adjacent(&e.raw().v).len())
            .sum::<usize>();
        let bytes = self.indexed.len()
            * (std::mem::size_of::<Arc<WalkEdge>>() + std::mem::size_of::<[Adjacency; 2]>())
            + links * std::mem::size_of::<(Arc<WalkEdge>, bool)>();
        let memory = self.graph_budget.reserve_memory(bytes)?;
        let mut indexed = Vec::new();
        let mut exits = Vec::new();
        indexed
            .try_reserve_exact(self.indexed.len())
            .map_err(|_| Error::Limit("spawn cursor index"))?;
        exits
            .try_reserve_exact(self.indexed.len())
            .map_err(|_| Error::Limit("spawn cursor exits"))?;
        for e in &self.indexed {
            indexed.push(e.clone());
            let mut rows: [Adjacency; 2] = std::array::from_fn(|_| Vec::new());
            for (row, node) in rows.iter_mut().zip([&e.raw().u, &e.raw().v]) {
                row.try_reserve_exact(graph.adjacent(node).len())
                    .map_err(|_| Error::Limit("spawn cursor adjacency"))?;
                row.extend(graph.adjacent(node).iter().cloned());
            }
            exits.push(rows);
        }
            (indexed, exits, bytes, memory)
        };
        Ok(SpawnAtCursor {
            request: ejection::SpawnAt { point, rider },
            topology: match selection {
                Selection::Shared(t) => Some(t),
                Selection::Snapshot | Selection::Live => None,
            },
            mode,
            phase: Phase::Nearest,
            spot: None,
            person: None,
            reuse: None,
            loops: 0,
            adjacent: 0,
            origin: 0,
            serial: self.serial,
            clock: self.clock,
            work: 0,
            indexed,
            exits,
            bytes,
            _memory: memory,
        })
    }
    pub fn advance_spawn_at_cursor(
        &mut self,
        c: &mut SpawnAtCursor,
        env: &dyn Environment,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<SpawnProgress, Error> {
        self.advance_checked(c, env, wardrobe, random, ready, None, None)
    }

    /// Ambient maintenance uses the resident grid (missing cells are solid)
    /// and the usual bounded neighbour, random-edge and station alternatives.
    /// Reject the final point before committing either a birth or a move.
    pub fn advance_ambient_cursor(
        &mut self,
        c: &mut SpawnAtCursor,
        env: &dyn Environment,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        accept: &mut dyn FnMut(&Person) -> Result<bool, Error>,
    ) -> Result<SpawnProgress, Error> {
        if matches!(c.mode, Mode::Callback) {
            return Err(Error::Invalid("physical callback cannot use ambient placement"));
        }
        self.advance_checked(c, env, wardrobe, random, &mut |_| true, Some(accept), None)
    }

    /// One offscreen maintenance choice. Neither the walk graph nor the
    /// crowd's weighted index can change during the call. A rejected final
    /// point is discarded, never suspended. Resumable choices use snapshots.
    #[allow(clippy::too_many_arguments)]
    pub fn place_ambient_spot(
        &mut self,
        graph: &WalkGraph,
        actor: Option<CityActorId>,
        spot: Spot,
        env: &dyn Environment,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        accept: &mut dyn FnMut(&Person) -> Result<bool, Error>,
    ) -> Result<SpawnProgress, Error> {
        let mut c = self.scatter_cursor(graph, actor, spot, Selection::Live)?;
        self.advance_checked(&mut c, env, wardrobe, random, &mut |_| true, Some(accept), Some(graph))
    }

    #[allow(clippy::too_many_arguments)]
    fn advance_checked(
        &mut self,
        c: &mut SpawnAtCursor,
        env: &dyn Environment,
        wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        accept: Option<&mut dyn FnMut(&Person) -> Result<bool, Error>>,
        live: Option<&WalkGraph>,
    ) -> Result<SpawnProgress, Error> {
        if self.fault.is_some()
            || c.clock != self.clock
            || c.serial != self.serial && !c.complete()
            || ![wardrobe.cold, wardrobe.warm]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        {
            return Err(Error::Invalid("stale actual spawn cursor"));
        }
        if c.complete() {
            return Ok(SpawnProgress::Ready);
        }
        if self.pending.is_some() {
            return Err(Error::Invalid("foreign pending spawn cursor"));
        }
        let allowance = self
            .limits
            .work
            .checked_sub(c.work)
            .filter(|n| *n > 0)
            .ok_or(Error::Limit("source spawn cursor work"))?;
        let q = Queries::new(env, allowance);
        let result = self.advance_spawn_cursor_inner(c, &q, wardrobe, random, ready, accept, live);
        self.last_work = allowance - q.left.get();
        c.work += self.last_work;
        if let Some(error) = q.fault.get() {
            return Err(error);
        }
        result
    }
    // Only skip the support request for a candidate we already have to reject.
    // Keep the original suspension phase for outdoor edges, as the graph can
    // change during a wait. Position always requires support, even on attempt 4.
    fn placement_indoor(
        &mut self,
        mode: Mode,
        sides: &mut SideBounds,
        edge: &Arc<WalkEdge>,
        q: &Queries<'_>,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<bool, SpawnProgress> {
        let cached = self.sides.get(&edge.serial().0)
            .filter(|m| edge.path().length() >= 2. && m.fresh(self.clock))
            .map(Sides::indoor);
        if !matches!(mode, Mode::Callback) && cached == Some(true) {
            return Ok(true);
        }
        if let Some(bounds) = sides.support(edge, ready) {
            return Err(SpawnProgress::Support(bounds));
        }
        Ok(cached.unwrap_or_else(|| self.indoor(q, edge, true)))
    }

    // Only retrying a real relocation can use this shortcut. Checking
    // freshness again on resume prevents a stale lane from initiating an
    // unprotected measurement of the rest of the edge.
    fn local_retry(&self, c: &SpawnAtCursor, edge: &WalkEdge) -> bool {
        matches!(c.mode, Mode::Relocate(_)) && c.loops > 0
            && edge.path().length() > 20.
            && self.sides.get(&edge.serial().0).is_some_and(|m| m.fresh(self.clock))
    }
    #[allow(clippy::too_many_arguments)]
    fn advance_spawn_cursor_inner(
        &mut self,
        c: &mut SpawnAtCursor,
        q: &Queries<'_>,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        mut accept: Option<&mut dyn FnMut(&Person) -> Result<bool, Error>>,
        live: Option<&WalkGraph>,
    ) -> Result<SpawnProgress, Error> {
        let mut sides = SideBounds { resident_only: live.is_some(), ..Default::default() };
        loop {
            match c.phase {
                Phase::Nearest => {
                    c.spot = self.nearest_inner(q, c.request.point[0], c.request.point[1]);
                    c.phase = if self.source_reuses() {
                        Phase::Reuse
                    } else if c.spot.is_some() {
                        Phase::Construct
                    } else {
                        Phase::Anywhere
                    };
                    c.loops = 0;
                }
                Phase::Anywhere => {
                    if c.loops > 0 {
                        if c.loops == 4 {
                            c.phase = Phase::Construct;
                            continue;
                        }
                        let e = &c.spot.as_ref().unwrap().edge;
                        if let Some(bounds) = sides.support(e, ready) {
                            return Ok(SpawnProgress::Support(bounds));
                        }
                        if !self.indoor(q, e, true) {
                            c.phase = Phase::Construct;
                            continue;
                        }
                    }
                    let e = cursor_anywhere(c, q, r)
                        .ok_or(Error::Invalid("source spawn cursor edges"))?;
                    c.spot = Some(Spot {
                        station: q.random(r) * e.path().length(),
                        edge: e,
                    });
                    c.loops += 1;
                }
                Phase::Reuse => {
                    let mut i=(q.random(r)*self.people.len() as f64).floor() as usize;
                    for _ in 0..8 {
                        let p=&self.people[i].data;
                        if !p.kept && p.state!=State::Hold { break; }
                        i=(q.random(r)*self.people.len() as f64).floor() as usize;
                    }
                    let actor=&self.people[i];
                    actor.revision.0.checked_add(1).ok_or(Error::Limit("Source person pose revision"))?;
                    let mut p=actor.data.clone();
                    if let Some(at)=c.spot.take(){p.edge=at.edge;p.station=at.station;}
                    p.state=State::Walk;p.vx=0.;p.vy=0.;p.cap=f64::INFINITY;p.stuck=0.;
                    p.hurt=None;p.grave=false;p.hold=None;p.target=None;p.kept=false;
                    c.reuse=Some((actor.id(),actor.revision));c.person=Some(p);
                    c.phase=Phase::PlaceIndoor;
                }
                Phase::Construct => {
                    c.person = Some(
                        self.construct_person(
                            c.spot
                                .take()
                                .ok_or(Error::Invalid("source spawn cursor spot"))?,
                            wardrobe,
                            q,
                            r,
                        )?,
                    );
                    c.phase = Phase::PlaceIndoor;
                }
                Phase::PlaceIndoor => {
                    let p = c.person.as_ref().unwrap();
                    let indoor = match self.placement_indoor(c.mode, &mut sides, &p.edge, q, ready) {
                        Ok(value) => value,
                        Err(hold) => return Ok(hold),
                    };
                    if indoor {
                        c.origin = if live.is_some() {
                            // sync_graph keeps serial order. An edge owned by
                            // this graph can still be absent from this index.
                            self.indexed.binary_search_by_key(&p.edge.serial().0, |e| e.serial().0)
                                .ok().filter(|&i| Arc::ptr_eq(&self.indexed[i], &p.edge))
                        } else {
                            c.indexed().iter().position(|e| Arc::ptr_eq(e, &p.edge))
                        }
                            .ok_or(Error::Invalid("spawn cursor selected edge"))?;
                        c.adjacent = 0;
                        c.phase = Phase::Adjacent;
                    } else {
                        c.phase = Phase::Position;
                    }
                }
                Phase::Adjacent => {
                    let p = c.person.as_ref().unwrap();
                    let end = usize::from(p.station > p.edge.path().length() / 2.);
                    let exits = if let Some(graph) = live {
                        let raw = p.edge.raw();
                        graph.adjacent(if end == 0 { &raw.u } else { &raw.v })
                    } else {
                        &c.exits()[c.origin][end]
                    };
                    if let Some((e, forward)) = exits.get(c.adjacent).cloned() {
                        if !q.charge() {
                            return Err(Error::Limit("source spawn cursor adjacent work"));
                        }
                        if Arc::ptr_eq(&e, &p.edge) {
                            c.adjacent += 1;
                            continue;
                        }
                        let indoor = match self.placement_indoor(c.mode, &mut sides, &e, q, ready) {
                            Ok(value) => value,
                            Err(hold) => return Ok(hold),
                        };
                        if indoor {
                            c.adjacent += 1;
                            continue;
                        }
                        let p = c.person.as_mut().unwrap();
                        p.edge = e.clone();
                        p.forward = forward;
                        p.station = if forward { 0. } else { e.path().length() };
                    } else {
                        c.phase = Phase::PlaceAnywhere;
                        c.loops = 0;
                        continue;
                    }
                    c.phase = Phase::PlaceAnywhere;
                    c.loops = 0;
                }
                Phase::PlaceAnywhere => {
                    if c.loops == 4 {
                        c.phase = Phase::Position;
                        continue;
                    }
                    let p = c.person.as_ref().unwrap();
                    if self.local_retry(c, &p.edge)
                        && !self.sides[&p.edge.serial().0].indoor()
                    {
                        // No more random draws or indoor queries before Position.
                        c.phase = Phase::Position;
                        continue;
                    }
                    let indoor = match self.placement_indoor(c.mode, &mut sides, &p.edge, q, ready) {
                        Ok(value) => value,
                        Err(hold) => return Ok(hold),
                    };
                    if !indoor {
                        c.phase = Phase::Position;
                        continue;
                    }
                    let e = if live.is_some() {
                        choose_edge(&self.indexed, Some((&self.reach, self.total_length)), q, r)
                    } else {
                        cursor_anywhere(c, q, r)
                    }
                        .ok_or(Error::Invalid("source spawn cursor place edges"))?;
                    let p = c.person.as_mut().unwrap();
                    p.station = q.random(r) * e.path().length();
                    p.edge = e;
                    c.loops += 1;
                }
                Phase::Position => {
                    let p = c.person.as_ref().unwrap();
                    let missing = if live.is_some() {
                        None
                    } else if self.local_retry(c, &p.edge) {
                        let bounds = retry_bounds(&p.edge, p.station);
                        (!ready(bounds)).then_some(bounds)
                    } else {
                        sides.support(&p.edge, ready)
                    };
                    if let Some(bounds) = missing {
                        return Ok(SpawnProgress::Support(bounds));
                    }
                    let p = c.person.as_mut().unwrap();
                    p.stuck = 0.;
                    p.cap = f64::INFINITY;
                    p.dodge = 0.;
                    p.dodge_to = 0.;
                    let (station, side) = (p.station, p.side);
                    self.position_walker(q, p);
                    // Ambient choices may already decline a bad point.
                    // A callback must keep the actual rider position.
                    if accept.is_none() && !matches!(c.mode, Mode::Callback) && q.on_track(p) {
                        let at = p.edge.path().at(station);
                        let r = Self::PAVEMENT_REACH + 2.;
                        let bounds = [[at.x - r, at.y - r], [at.x + r, at.y + r]];
                        if !ready(bounds) {
                            (p.station, p.side) = (station, side);
                            return Ok(SpawnProgress::Support(bounds));
                        }
                        let mut p = c.person.take().unwrap();
                        self.place_on_pavement(q, &mut p, station, c.indexed());
                        c.person = Some(p);
                    }
                    let p = c.person.as_mut().unwrap();
                    if let Some(check) = accept.as_mut()
                        && (!q.standing_room(p, p.x, p.y) || !check(p)?)
                    {
                        return Ok(SpawnProgress::Support([[p.x, p.y]; 2]));
                    }
                    if let Some(error) = q.fault.get() {
                        return Err(error);
                    }
                    if matches!(c.mode, Mode::Callback) {
                        [p.x, p.y] = c.request.point;
                        p.then = None;
                        if let Some(rider) = c.request.rider {
                            p.appearance.look = rider.look;
                            p.rider_seed = rider.seed;
                            if let Some(seed) = rider.seed {
                                p.appearance.choice = (seed % 14) as usize;
                            }
                        }
                    }
                    if let Mode::Relocate(id) = c.mode {
                        self.people.iter_mut().find(|p| p.id() == id)
                            .ok_or(Error::Invalid("Source scatter retired full ID"))?.data = c.person.take().unwrap();
                    } else {
                        if c.reuse.is_none(){self.serial = self.serial.checked_add(1).ok_or(Error::Limit("crowd serial"))?;}
                        self.pending_reuse=c.reuse;
                        self.pending = c.person.take();
                        self.pending_spawn = matches!(c.mode, Mode::Callback).then_some(c.request);
                    }
                    c.phase = Phase::Complete;
                    return Ok(SpawnProgress::Ready);
                }
                Phase::Complete => return Ok(SpawnProgress::Ready),
            }
        }
    }
    /// Borrowed by the authenticated same-Crowd unconsumed E receipt. Partial
    /// cursors have not changed serial; a completed callback must be the exact
    /// last staging request. Refusals keep the actual cursor with its caller.
    pub fn discard_unpublished_spawn_at(&mut self,cursor:&mut Option<SpawnAtCursor>)->Result<(),Error>{
        let c=cursor.as_ref().ok_or(Error::Invalid("missing unconsumed spawn cursor"))?;
        if !matches!(c.mode,Mode::Callback)||c.clock!=self.clock{return Err(Error::Invalid("unconsumed spawn cursor phase"));}
        let serial=c.serial;let rollback=c.complete()&&c.reuse.is_none();
        if c.complete(){
            if self.pending_spawn!=Some(c.request)||rollback&&serial.checked_add(1)!=Some(self.serial){return Err(Error::Invalid("intervening unpublished callback"));}
        }else if serial!=self.serial||self.pending.is_some(){return Err(Error::Invalid("intervening partial callback"));}
        self.cancel_spawn_at_cursor(cursor.take().expect("validated actual cursor"))?;
        if rollback{self.serial=serial;}Ok(())
    }
    pub fn cancel_spawn_at_cursor(&mut self, c: SpawnAtCursor) -> Result<(), Error> {
        if c.complete() {
            if matches!(c.mode, Mode::Relocate(_)) {
                return Err(Error::Invalid("already published Source scatter"));
            }
            if matches!(c.mode, Mode::Callback) && self.pending_spawn != Some(c.request)
                || matches!(c.mode, Mode::Add) && self.pending.as_ref().is_none_or(|p| p.serial != c.serial) {
                return Err(Error::Invalid("foreign prepared spawn cursor"));
            }
            self.pending = None;
            self.pending_spawn = None;
            self.pending_reuse=None;
        }
        Ok(())
    }
}
impl Crowd {
    pub(super) fn position_walker(&mut self, q: &Queries<'_>, p: &mut Person) {
        let station = p.station;
        for k in 0..=POSITION_ATTEMPTS {
            p.station = retry_station(station, k, p.edge.path().length());
            let mut point = self.spot(q, p, 0.);
            // The final two retries reach opposite ends of a short
            // crossing. Either one can lead to a usable approach.
            if k >= POSITION_ATTEMPTS - 1 {
                point = q.approach_spot(p, point);
            }
            if k == POSITION_ATTEMPTS || q.standing_room(p, point.0, point.1) {
                (p.x, p.y, p.heading) = point;
                break;
            }
        }
        // A whole side of a street can be occupied by a junction.
        // Look for its opposite pavement within the same survey.
        if p.edge.side() > 0. && q.on_track(p) {
            let previous = (p.station, p.side);
            for k in 0..=POSITION_ATTEMPTS {
                p.station = retry_station(station, k, p.edge.path().length());
                p.side = -previous.1;
                let point = self.spot(q, p, 0.);
                if q.standing_room(p, point.0, point.1) && q.road(point.0, point.1) == Some(false) {
                    (p.x, p.y, p.heading) = point;
                    return;
                }
            }
            (p.station, p.side) = previous;
        }
    }
}

const POSITION_ATTEMPTS: usize = 20;

fn retry_station(station: f64, k: usize, length: f64) -> f64 {
    let sign = if k % 2 == 1 { 1. } else { -1. };
    clamp(station + sign * ((k as f64) / 2.).ceil(), 0., length)
}

// With fresh sides, spot only reads the actual station and the 20
// alternative positions. Evaluate those same points, including clamping
// and bend normals. A rail-side correction stays within the measured
// reach. An approach at the very end uses at most 1.6 m of the two
// metre query margin around each lateral offset.
fn retry_bounds(edge: &WalkEdge, station: f64) -> [[f64; 2]; 2] {
    let reach = super::paths::side_measure_reach(edge)
        .max(edge.raw().width / 2.).max(edge.side().abs());
    let path = edge.path();
    let mut bounds = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for k in 0..=POSITION_ATTEMPTS {
        let p = path.at(retry_station(station, k, path.length()));
        let (sin, cos) = p.ang.sin_cos();
        for (i, (x, normal)) in [(p.x, sin), (p.y, cos)].into_iter().enumerate() {
            let margin = 2. + reach * normal.abs();
            bounds[0][i] = bounds[0][i].min(x - margin);
            bounds[1][i] = bounds[1][i].max(x + margin);
        }
    }
    bounds
}

// Indoor, adjacent and position can request the same envelope in succession.
// All candidates in one advance belong to one graph with unique edge serials.
// Cache only immutable geometry on the stack. Even a hit must ask the host
// again for readiness and pins. Nothing survives a yield or graph change.
#[derive(Default)]
struct SideBounds {
    resident_only: bool,
    last: Option<(u64, [[f64; 2]; 2])>,
}
impl SideBounds {
    fn support(
        &mut self,
        edge: &WalkEdge,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Option<[[f64; 2]; 2]> {
        if self.resident_only {
            return None;
        }
        let serial = edge.serial().0;
        let bounds = match self.last {
            Some((key, bounds)) if key == serial => bounds,
            _ => {
                let bounds = side_bounds(edge);
                self.last = Some((serial, bounds));
                bounds
            }
        };
        (!ready(bounds)).then_some(bounds)
    }
}

fn side_bounds(edge: &WalkEdge) -> [[f64; 2]; 2] {
    // Path::at uses a constant normal per segment. Side probes and
    // zero-dodge placement move along that normal, never by the full
    // lateral reach down the length of a street. Include both ends of
    // every segment, including both normals at each bend. Keep 0.75 m
    // for thin-wall tests and the original 2 m query margin. Cap each
    // axis at the prior envelope (thin probes start >=1 m inside it).
    let reach = super::paths::side_measure_reach(edge)
        .max(edge.raw().width / 2.).max(edge.side().abs());
    let path = edge.path();
    let mut bounds = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for (ends, angle) in path.pts().windows(2).zip(&path.angs()[1..]) {
        let (sin, cos) = angle.sin_cos();
        for (axis, component) in [sin, cos].into_iter().enumerate() {
            let margin = 2. + reach.min(reach * component.abs() + 0.75);
            let (a, b) = (ends[0][axis], ends[1][axis]);
            bounds[0][axis] = bounds[0][axis].min(a.min(b) - margin);
            bounds[1][axis] = bounds[1][axis].max(a.max(b) + margin);
        }
    }
    bounds
}
fn cursor_anywhere(
    c: &SpawnAtCursor,
    q: &Queries<'_>,
    r: &mut dyn FnMut() -> f64,
) -> Option<Arc<WalkEdge>> {
    let lengths = c.topology.as_ref().map(|t| (t.reach.as_slice(), t.total_length));
    choose_edge(c.indexed(), lengths, q, r)
}
fn choose_edge(
    edges: &[Arc<WalkEdge>],
    lengths: Option<(&[f64], f64)>,
    q: &Queries<'_>,
    r: &mut dyn FnMut() -> f64,
) -> Option<Arc<WalkEdge>> {
    let draw = q.random(r);
    let mut x = if let Some((reach, total_length)) = lengths {
        let x = draw * total_length;
        if let Some(i) = Crowd::unambiguous_edge(reach, total_length, x, || true) {
            // Preserve the work limit and receipt of the original subtraction
            // loop, including a refusal part way through a suspended choice.
            return q.charge_many(i + 1).then(|| edges[i].clone());
        }
        x
    } else {
        draw * edges.iter().map(|e| e.path().length()).sum::<f64>()
    };
    for e in edges {
        if !q.charge() {
            return None;
        }
        x -= e.path().length();
        if x < 0. {
            return Some(e.clone());
        }
    }
    edges.first().cloned()
}

#[cfg(test)]
mod sampling_tests;

#[cfg(test)]
mod scatter_tests {
    use super::*;

    #[test]
    fn first_scatter_keeps_constructor_order_and_rechecks_retired_edges() {
        let mut graph = WalkGraph::default();
        let add = |graph: &mut WalkGraph, id: &str, x: i32| {
            graph.add_batch(serde_json::from_value(serde_json::json!([
                {"id":id,"u":"a","v":id,"hw":"footway","width":4,"pts":[[0,0],[x,0]]}
            ])).unwrap()).unwrap()
        };
        let first = add(&mut graph, "first", 10);
        let other = add(&mut graph, "other", 20);
        let initial = PopulationTopology::prepare(&graph, graph.edges()).unwrap();
        let extra = add(&mut graph, "extra", 30);
        let crowd = Crowd::new(&graph, Limits { people: 2, ..Default::default() }).unwrap();
        let spot = Spot { edge: first.edges()[0].clone(), station: 5. };
        let held = {
            let mut batch = ScatterBatch::initial(&graph, &initial);
            let held = batch.begin(&crowd, None, spot.clone()).unwrap();
            assert!(Arc::ptr_eq(held.topology.as_ref().unwrap(), &initial));
            assert_eq!(held.indexed().len(), 2);
            assert_eq!(held.exits()[0][0].len(), 2);
            let outside = Spot { edge: extra.edges()[0].clone(), station: 5. };
            let live = batch.begin(&crowd, None, outside).unwrap();
            assert_eq!(live.indexed().len(), 3);
            assert_eq!(live.exits()[0][0].len(), 3);
            held
        };
        graph.release(other).unwrap();
        let mut crowd = crowd;
        crowd.sync_graph(&graph).unwrap();
        let next = ScatterBatch::initial(&graph, &initial).begin(&crowd, None, spot).unwrap();
        assert_eq!(next.indexed()[1].raw().id, "extra");
        assert_eq!(held.indexed()[1].raw().id, "other");
    }

    #[test]
    fn uninterrupted_choices_share_exits_but_held_choices_keep_their_original_neighbours() {
        let mut graph = WalkGraph::default();
        let initial = graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"first","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]}
        ])).unwrap()).unwrap();
        let crowd = Crowd::new(&graph, Limits { people: 2, ..Default::default() }).unwrap();
        let spot = Spot { edge: initial.edges()[0].clone(), station: 5. };
        let held = {
            let mut batch = ScatterBatch::new(&graph);
            let first = batch.begin(&crowd, None, spot.clone()).unwrap();
            let bytes = graph.budget().usage().bytes;
            let second = batch.begin(&crowd, None, spot.clone()).unwrap();
            assert!(Arc::ptr_eq(first.topology.as_ref().unwrap(), second.topology.as_ref().unwrap()));
            assert_eq!(graph.budget().usage().bytes, bytes);
            first
        };
        let _extension = graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"second","u":"b","v":"c","hw":"footway","width":4,"pts":[[20,0],[40,0]]}
        ])).unwrap()).unwrap();
        let before = graph.budget().usage().bytes;
        {
            // The crowd index can predate the graph's new connected street.
            let next = ScatterBatch::new(&graph).begin(&crowd, None, spot.clone()).unwrap();
            let ordinary = crowd.begin_population_add(&graph, spot).unwrap();
            let exits = |c: &SpawnAtCursor| c.exits()[0][1].iter()
                .map(|(edge, forward)| (edge.serial(), *forward)).collect::<Vec<_>>();
            assert_eq!(exits(&next), exits(&ordinary));
            assert_eq!(exits(&next).len(), exits(&held).len() + 1);
        }
        assert_eq!(graph.budget().usage().bytes, before);
    }
}
