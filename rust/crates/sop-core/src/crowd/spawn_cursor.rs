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
    Construct,
    PlaceIndoor,
    Adjacent,
    PlaceAnywhere,
    Position,
    Complete,
}
pub struct SpawnAtCursor {
    request: ejection::SpawnAt,
    phase: Phase,
    spot: Option<Spot>,
    person: Option<Person>,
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
impl SpawnAtCursor {
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn work(&self) -> usize {
        self.work
    }
    pub fn complete(&self) -> bool {
        self.phase == Phase::Complete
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
        if self.fault.is_some()
            || self.pending.is_some()
            || self.available() == 0
            || self.indexed.is_empty()
            || !point.into_iter().all(|v| v.is_finite() && v.abs() < 1e8)
            || self
                .graph_anchor
                .as_ref()
                .is_none_or(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("actual spawn cursor phase/owner"));
        }
        let links = self
            .indexed
            .iter()
            .map(|e| graph.adjacent(&e.raw().u).len() + graph.adjacent(&e.raw().v).len())
            .sum::<usize>();
        let bytes = std::mem::size_of::<SpawnAtCursor>()
            + self.indexed.len()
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
        Ok(SpawnAtCursor {
            request: ejection::SpawnAt { point, rider },
            phase: Phase::Nearest,
            spot: None,
            person: None,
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
        let result = self.advance_spawn_cursor_inner(c, &q, wardrobe, random, ready);
        self.last_work = allowance - q.left.get();
        c.work += self.last_work;
        if let Some(error) = q.fault.get() {
            return Err(error);
        }
        result
    }
    fn advance_spawn_cursor_inner(
        &mut self,
        c: &mut SpawnAtCursor,
        q: &Queries<'_>,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<SpawnProgress, Error> {
        loop {
            match c.phase {
                Phase::Nearest => {
                    c.spot = self.nearest_inner(q, c.request.point[0], c.request.point[1]);
                    c.phase = if c.spot.is_some() {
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
                        if let Some(bounds) = side_support(e, ready) {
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
                    if let Some(bounds) = side_support(&p.edge, ready) {
                        return Ok(SpawnProgress::Support(bounds));
                    }
                    if self.indoor(q, &p.edge, true) {
                        c.origin = c
                            .indexed
                            .iter()
                            .position(|e| Arc::ptr_eq(e, &p.edge))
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
                    if let Some((e, forward)) = c.exits[c.origin][end].get(c.adjacent) {
                        if !q.charge() {
                            return Err(Error::Limit("source spawn cursor adjacent work"));
                        }
                        if Arc::ptr_eq(e, &p.edge) {
                            c.adjacent += 1;
                            continue;
                        }
                        if let Some(bounds) = side_support(e, ready) {
                            return Ok(SpawnProgress::Support(bounds));
                        }
                        if self.indoor(q, e, true) {
                            c.adjacent += 1;
                            continue;
                        }
                        let p = c.person.as_mut().unwrap();
                        p.edge = e.clone();
                        p.forward = *forward;
                        p.station = if *forward { 0. } else { e.path().length() };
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
                    if let Some(bounds) = side_support(&p.edge, ready) {
                        return Ok(SpawnProgress::Support(bounds));
                    }
                    if !self.indoor(q, &p.edge, true) {
                        c.phase = Phase::Position;
                        continue;
                    }
                    let e = cursor_anywhere(c, q, r)
                        .ok_or(Error::Invalid("source spawn cursor place edges"))?;
                    let p = c.person.as_mut().unwrap();
                    p.station = q.random(r) * e.path().length();
                    p.edge = e;
                    c.loops += 1;
                }
                Phase::Position => {
                    let p = c.person.as_mut().unwrap();
                    if let Some(bounds) = side_support(&p.edge, ready) {
                        return Ok(SpawnProgress::Support(bounds));
                    }
                    p.stuck = 0.;
                    p.cap = f64::INFINITY;
                    p.dodge = 0.;
                    p.dodge_to = 0.;
                    let mut point = self.spot(q, p, 0.);
                    let station = p.station;
                    for k in 1..=20 {
                        if !q.blocked(point.0, point.1, 0.) {
                            break;
                        }
                        p.station = clamp(
                            station + if k % 2 == 1 { 1. } else { -1. } * ((k as f64) / 2.).ceil(),
                            0.,
                            p.edge.path().length(),
                        );
                        point = self.spot(q, p, 0.);
                    }
                    (p.x, p.y, p.heading) = point;
                    if let Some(error) = q.fault.get() {
                        return Err(error);
                    }
                    [p.x, p.y] = c.request.point;
                    p.then = None;
                    if let Some(rider) = c.request.rider {
                        p.appearance.look = rider.look;
                        p.rider_seed = rider.seed;
                        if let Some(seed) = rider.seed {
                            p.appearance.choice = (seed % 14) as usize;
                        }
                    }
                    self.serial = self
                        .serial
                        .checked_add(1)
                        .ok_or(Error::Limit("crowd serial"))?;
                    self.pending = c.person.take();
                    self.pending_spawn = Some(c.request);
                    c.phase = Phase::Complete;
                    return Ok(SpawnProgress::Ready);
                }
                Phase::Complete => return Ok(SpawnProgress::Ready),
            }
        }
    }
    pub fn cancel_spawn_at_cursor(&mut self, c: SpawnAtCursor) -> Result<(), Error> {
        if c.complete() {
            if self.pending_spawn != Some(c.request) {
                return Err(Error::Invalid("foreign prepared spawn cursor"));
            }
            self.pending = None;
            self.pending_spawn = None;
        }
        Ok(())
    }
}
fn side_support(
    edge: &Arc<WalkEdge>,
    ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
) -> Option<[[f64; 2]; 2]> {
    let margin = 14f64.max(edge.raw().width / 2.) + 2.;
    let mut bounds = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for p in edge.path().pts() {
        for a in 0..2 {
            bounds[0][a] = bounds[0][a].min(p[a] - margin);
            bounds[1][a] = bounds[1][a].max(p[a] + margin);
        }
    }
    (!ready(bounds)).then_some(bounds)
}
fn cursor_anywhere(
    c: &SpawnAtCursor,
    q: &Queries<'_>,
    r: &mut dyn FnMut() -> f64,
) -> Option<Arc<WalkEdge>> {
    let mut x = q.random(r) * c.indexed.iter().map(|e| e.path().length()).sum::<f64>();
    for e in &c.indexed {
        if !q.charge() {
            return None;
        }
        x -= e.path().length();
        if x < 0. {
            return Some(e.clone());
        }
    }
    c.indexed.first().cloned()
}
