//! police.ts's bidirectional emergency network. The host supplies ordered,
//! complete real nearby graph receipts for queries. Only sync may inspect the
//! owned learned subset; its provisional pavement costs never guide a route.
use crate::{
    network::*,
    routing::{Heap, Scratch, SearchLimits},
};
#[path = "search.rs"]
mod search;
pub use search::{Look, Lookout, Search};
#[path="ahead.rs"]mod ahead;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::Arc,
};
// Every candidate is already owned by this immutable Network, whose complete
// edge union is checked below at65,536. Keep repeated callbacks/order exactly;
// a scratch index needs no second strong edge reference.
type CandidateIndex = u16;
const CANDIDATE_LIMIT:usize=250_000;
const NETWORK_EDGE_LIMIT:usize=CandidateIndex::MAX as usize+1;
// The semantic callback ceiling is not a cold allocation requirement. Each
// actual ordered scratch growth is paid before reserve; duplicates stay intact.
#[derive(Debug,Default)]
struct Candidates { values:Vec<CandidateIndex>, memory:Option<GraphMemory> }
impl Candidates {
    fn clear(&mut self){self.values.clear();}
    fn iter(&self)->std::slice::Iter<'_,CandidateIndex>{self.values.iter()}
    fn push(&mut self,value:CandidateIndex,budget:&GraphBudget)->Result<(),NetworkError>{
        if self.values.len()==CANDIDATE_LIMIT{return Err(NetworkError::Limit("police nearby edges"));}
        if self.values.len()==self.values.capacity(){
            let capacity=(self.values.len()+1).checked_next_power_of_two()
                .map(|n|n.min(CANDIDATE_LIMIT)).ok_or(NetworkError::Limit("police candidate capacity"))?;
            // Old allocation/credit remains live through realloc. A refusal
            // preserves it; callers clear the unpublished query prefix.
            let memory=budget.reserve_memory(capacity*std::mem::size_of::<CandidateIndex>())?;
            self.values.try_reserve_exact(capacity-self.values.len())
                .map_err(|_|NetworkError::Limit("police candidate allocation"))?;
            if self.values.capacity()>capacity{self.values=Vec::new();return Err(NetworkError::Limit("police candidate invoice"));}
            self.memory=Some(memory);
        }
        self.values.push(value);Ok(())
    }
}
// std HashMap's 7/8 load table: payload, control bytes and group/alignment
// tail. Typed entries include their real padding. Check actual capacities too.
fn table_bytes<T>(entries:usize)->Option<usize>{
    if entries==0{return Some(0);}
    let buckets=entries.checked_mul(8)?.div_ceil(7).checked_next_power_of_two()?.max(4);
    buckets.checked_mul(std::mem::size_of::<T>().checked_add(1)?)?
        .checked_add(16+std::mem::align_of::<T>())
}
fn arc_name_bytes(length:usize)->Option<usize>{
    let align=std::mem::align_of::<usize>();
    Some(length.checked_add(2*std::mem::size_of::<usize>()+align-1)? & !(align-1))
}

/// Candidate order is the Source tile/edge order, including repeated receipts.
/// Callbacks borrow graph-owned edges and cannot fabricate an admitted edge.
pub trait Nearby {
    /// Synchronization alone may see a genuine learned subset. Return false
    /// when receipts are missing; query/endpoint methods remain strict.
    fn learned_drive(
        &mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<bool, NetworkError> {
        self.drive(at, radius, visit)?;
        Ok(true)
    }
    fn drive(
        &mut self,
        at: Point,
        radius: f64,
        visit: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<(), NetworkError>;
    fn walk(
        &mut self,
        at: Point,
        radius: f64,
        visit: &mut dyn FnMut(&Arc<WalkEdge>),
    ) -> Result<(), NetworkError>;
}
// This adapter is private to Network::refresh; route queries cannot opt in.
struct Learned<'a> { near: &'a mut dyn Nearby, complete: bool }
impl Nearby for Learned<'_> {
    fn drive(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<DriveEdge>)) -> Result<(), NetworkError> {
        self.complete &= self.near.learned_drive(at, radius, visit)?;
        Ok(())
    }
    fn walk(&mut self, at: Point, radius: f64, visit: &mut dyn FnMut(&Arc<WalkEdge>)) -> Result<(), NetworkError> {
        self.near.walk(at, radius, visit)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Drive(EdgeSerial),
    Walk(EdgeSerial),
}
#[derive(Clone, Debug)]
enum Owner {
    Drive(Arc<DriveEdge>),
    Walk(Arc<WalkEdge>),
}
impl Owner {
    fn raw(&self) -> &RawStreetEdge {
        match self {
            Self::Drive(e) => e.raw(),
            Self::Walk(e) => e.raw(),
        }
    }
    fn live(&self) -> bool {
        match self {
            Self::Drive(e) => e.refs() > 0,
            Self::Walk(e) => e.refs() > 0,
        }
    }
    fn key(&self) -> Key {
        match self {
            Self::Drive(e) => Key::Drive(e.serial()),
            Self::Walk(e) => Key::Walk(e.serial()),
        }
    }
}
#[derive(Debug)]
struct Edge {
    owner: Owner,
    mid: Option<Arc<Polyline>>,
    pavement: bool,
    pavement_complete: bool,
    order: u64,
}
impl Edge {
    fn line(&self) -> &Polyline {
        match &self.owner {
            Owner::Drive(_) => self.mid.as_ref().unwrap(),
            Owner::Walk(e) => e.path(),
        }
    }
    fn target(&self, back: bool) -> &str {
        let raw = self.owner.raw();
        if back { &raw.u } else { &raw.v }
    }
    fn foot(&self) -> bool {
        matches!(self.owner, Owner::Walk(_))
    }
    fn cost(&self) -> f64 {
        if !self.foot() {
            1.
        } else if self.pavement {
            10.
        } else {
            3.
        }
    }
}
#[derive(Clone, Debug)]
struct Link {
    edge: usize,
    back: bool,
    next: u32,
}
#[derive(Debug)]
struct Node {
    at: Point,
    first: u32,
    last: u32,
}
#[derive(Clone, Copy, Debug)]
struct Hit {
    edge: usize,
    s: f64,
    d: f64,
}

// Target-checked upper layout for the recorded Ujezd wasm quote proof. The
// production quote itself always uses actual size_of, including all padding.
#[cfg(target_pointer_width="32")]
const _:()=assert!(std::mem::size_of::<Network>()<=512
    &&std::mem::size_of::<Edge>()<=80&&std::mem::size_of::<Link>()<=16
    &&std::mem::size_of::<(Key,usize)>()<=24
    &&std::mem::size_of::<(Arc<str>,Node)>()<=40);

/// One immutable actual-graph snapshot. Rebuild only on the host's graph revision,
/// never every frame. Old edges stay genuinely pinned and charged by GraphBudget;
/// live refs/identities are checked before producing a new route.
#[derive(Debug)]
pub struct Network {
    drive: DriveGraphIdentity,
    walk: WalkGraphIdentity,
    drive_count: u64,
    walk_count: u64,
    drive_len: usize,
    walk_len: usize,
    edges: Vec<Edge>,
    index: HashMap<Key, usize>,
    nodes: HashMap<Arc<str>, Node>,
    links: Vec<Link>,
    maximum_node_len:usize,
    bytes: usize,
    next_order: u64,
    work: Cell<usize>,
    candidates: RefCell<Candidates>,
    budget:GraphBudget,
    _memory: GraphMemory,
}
#[derive(Debug)]
pub struct Way {
    line: Polyline,
    foot: Vec<(f64, f64)>,
    owners: Vec<Owner>,
    drive: DriveGraphIdentity,
    walk: WalkGraphIdentity,
    _allocation: crate::network::OwnedAllocation,
}
impl Way {
    pub fn line(&self) -> &Polyline {
        &self.line
    }
    pub fn foot(&self) -> &[(f64, f64)] {
        &self.foot
    }
    pub fn valid(&self, drive: &DriveGraph, walk: &WalkGraph) -> bool {
        drive.owns_identity(&self.drive)
            && walk.owns_identity(&self.walk)
            && self.owners.iter().all(Owner::live)
    }
}
fn drivable(e: &RawStreetEdge) -> bool {
    matches!(e.hw.as_str(), "pedestrian" | "footway" | "path" | "track")
        && !e.bridge
        && !e.tunnel
        && (e.hw == "pedestrian" || e.width >= 4.)
}
fn on_level(e: &RawStreetEdge, level: i32) -> bool {
    if level < 0 {
        e.tunnel
    } else if level > 0 {
        e.bridge
    } else {
        !e.bridge && !e.tunnel
    }
}
fn point(p: Point) -> Result<(), NetworkError> {
    if p.iter().all(|n| n.is_finite()) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("police route point"))
    }
}
impl Network {
    pub fn prepare(
        drive: &DriveGraph,
        walk: &WalkGraph,
        near: &mut impl Nearby,
    ) -> Result<Self, NetworkError> {
        Self::refresh(None, drive, walk, near)
    }
    pub fn incomplete_edges(&self) -> usize {
        self.edges.iter().filter(|e| !e.pavement_complete).count()
    }
    pub fn refresh(
        previous: Option<&Self>,
        drive: &DriveGraph,
        walk: &WalkGraph,
        near: &mut impl Nearby,
    ) -> Result<Self, NetworkError> {
        if previous.is_some_and(|p| !drive.owns_identity(&p.drive) || !walk.owns_identity(&p.walk))
        {
            return Err(NetworkError::Invalid("foreign previous police network"));
        }
        if !drive.budget().same_owner(walk.budget()) {
            return Err(NetworkError::Invalid("police graph budget owner"));
        }
        let count = drive
            .edges()
            .len()
            .checked_add(walk.edges().iter().filter(|e| drivable(e.raw())).count())
            .filter(|n| *n <= NETWORK_EDGE_LIMIT)
            .ok_or(NetworkError::Limit("police network edges"))?;
        let bytes=Self::preparation_bytes(drive,walk)?;
        let memory = drive.budget().reserve_memory(bytes)?;
        let mut result = Self {
            drive: drive.identity(),
            walk: walk.identity(),
            drive_count: drive.count(),
            walk_count: walk.count(),
            drive_len: drive.edges().len(),
            walk_len: walk.edges().len(),
            edges: Vec::with_capacity(count),
            index: HashMap::with_capacity(count),
            nodes: HashMap::with_capacity(count.saturating_mul(2)),
            links: Vec::with_capacity(count * 2),
            maximum_node_len:0,
            bytes,
            next_order: previous.map_or(0, |p| p.next_order),
            work: Cell::new(0),
            candidates: RefCell::new(Candidates::default()),
            budget:drive.budget().clone(),
            _memory: memory,
        };
        for e in drive.edges() {
            if e.refs() == 0 {
                return Err(NetworkError::Invalid("retired police street"));
            }
            let old =
                previous.and_then(|p| p.index.get(&Key::Drive(e.serial())).map(|i| &p.edges[*i]));
            let order = result.order(old)?;
            // The pavement queries below need only the centre lines and
            // Drive serials. Wait for learned order before building junctions.
            let mid = match old {
                Some(Edge { owner: Owner::Drive(prior), mid: Some(line), .. })
                    if Arc::ptr_eq(e, prior) => Arc::clone(line),
                _ => Arc::new(Polyline::new(e.raw().pts.clone())?),
            };
            result.index.insert(Key::Drive(e.serial()), result.edges.len());
            result.edges.push(Edge {
                owner: Owner::Drive(e.clone()),
                mid: Some(mid),
                pavement: false,
                pavement_complete: true,
                order,
            });
        }
        for e in walk.edges().iter().filter(|e| drivable(e.raw())) {
            let old =
                previous.and_then(|p| p.index.get(&Key::Walk(e.serial())).map(|i| &p.edges[*i]));
            let (pavement, pavement_complete) = if let Some(old) = old.filter(|e| e.pavement_complete) {
                (old.pavement, true)
            } else {
                let mut learned = Learned { near, complete: true };
                let value = result.pavement(e, &mut learned)?;
                (value, learned.complete)
            };
            if e.refs() == 0 {
                return Err(NetworkError::Invalid("retired police path"));
            }
            let order = result.order(old)?;
            result.edges.push(Edge {
                owner: Owner::Walk(e.clone()),
                mid: None,
                pavement,
                pavement_complete,
                order,
            });
        }
        // Orders are unique by construction across BOTH graphs. In-place
        // unstable sorting needs no second Edge Vec or sort allocation.
        result.edges.sort_unstable_by_key(|e|e.order);
        // connect writes the final index, including any moved Drive edges.
        for i in 0..result.edges.len(){result.connect(i,previous);}
        if result.allocated_bytes()>bytes{return Err(NetworkError::Limit("actual police network invoice"));}
        Ok(result)
    }
    fn order(&mut self, old: Option<&Edge>) -> Result<u64, NetworkError> {
        if let Some(old) = old {
            return Ok(old.order);
        }
        self.next_order = self
            .next_order
            .checked_add(1)
            .ok_or(NetworkError::Limit("police edge order"))?;
        Ok(self.next_order)
    }
    fn charge(&self, n: usize) -> Result<(), NetworkError> {
        let work = self
            .work
            .get()
            .checked_add(n)
            .filter(|n| *n <= 20_000_000)
            .ok_or(NetworkError::Limit("police route work"))?;
        self.work.set(work);
        Ok(())
    }
    /// A search may reach a path at the edge of the loaded map, or a long one that
    /// leaves it. Until the streets beside it are known it counts as a pavement:
    /// the slow choice, so no vehicle turns onto it by mistake.
    fn beside_street(&self, e: &WalkEdge, near: &mut impl Nearby) -> Result<bool, NetworkError> {
        let mut known = Learned { near, complete: true };
        let beside = self.pavement(e, &mut known)?;
        Ok(beside || !known.complete)
    }
    fn pavement(&self, e: &WalkEdge, near: &mut impl Nearby) -> Result<bool, NetworkError> {
        if e.raw().hw == "pedestrian" {
            return Ok(false);
        }
        let mut beside = 0;
        for k in [0.25, 0.5, 0.75] {
            let p = e.path().at(e.path().length() * k);
            if let Some(hit) = self.nearest([p.x, p.y], 9., false, None, near)?
                && (self.edges[hit.edge].line().at(hit.s).ang - p.ang)
                    .cos()
                    .abs()
                    > 0.8
            {
                beside += 1;
            }
        }
        Ok(beside >= 2)
    }
    /// Typed whole construction/retained bound, before the first allocation.
    /// Existing Graph edges retain their own payload leases; this pays every
    /// new Network-owned allocation, including old/new snapshot overlap.
    pub fn preparation_bytes(drive:&DriveGraph,walk:&WalkGraph)->Result<usize,NetworkError>{
        if !drive.budget().same_owner(walk.budget()) {return Err(NetworkError::Invalid("police graph budget owner"));}
        let count=drive.edges().len().checked_add(walk.edges().iter().filter(|e|drivable(e.raw())).count())
            .filter(|&n|n<=NETWORK_EDGE_LIMIT).ok_or(NetworkError::Limit("police network edges"))?;
        let bytes=(||{
            let nodes=count.checked_mul(2)?;
            let mut bytes=std::mem::size_of::<Self>().checked_add(count.checked_mul(std::mem::size_of::<Edge>())?)?
                .checked_add(table_bytes::<(Key,usize)>(count)?)?
                .checked_add(table_bytes::<(Arc<str>,Node)>(nodes)?)?
                // Exactly two directed links per edge, stored together.
                .checked_add(nodes.checked_mul(std::mem::size_of::<Link>())?)?;
            for e in drive.edges().iter().map(|e|e.raw()).chain(walk.edges().iter().filter(|e|drivable(e.raw())).map(|e|e.raw())){
                bytes=bytes.checked_add(arc_name_bytes(e.u.len())?.checked_add(arc_name_bytes(e.v.len())?)?)?;
            }
            for e in drive.edges(){
                // Charge the complete centre line in each immutable snapshot,
                // even when an unchanged Drive edge reuses its previous Arc.
                let points = e.raw().pts.len();
                bytes = bytes.checked_add(std::mem::size_of::<Polyline>() + 2 * std::mem::size_of::<usize>())?
                    .checked_add(points.checked_mul(std::mem::size_of::<Point>() + 2 * std::mem::size_of::<f64>())?)?;
            }
            Some(bytes)
        })().ok_or(NetworkError::Limit("police network bytes"))?;
        Ok(bytes)
    }
    fn allocated_bytes(&self)->usize{
        std::mem::size_of::<Self>()+self.edges.capacity()*std::mem::size_of::<Edge>()
            +table_bytes::<(Key,usize)>(self.index.capacity()).unwrap_or(usize::MAX/4)
            +table_bytes::<(Arc<str>,Node)>(self.nodes.capacity()).unwrap_or(usize::MAX/4)
            + self.links.capacity() * std::mem::size_of::<Link>()
            + self.nodes.keys().map(|key| arc_name_bytes(key.len()).unwrap()).sum::<usize>()
            + self.edges.iter().filter_map(|edge| edge.mid.as_ref())
                .map(|line| line.retained_bytes() + 2 * std::mem::size_of::<usize>()).sum::<usize>()
    }

    fn adjacent(&self, node: &Node) -> impl Iterator<Item = &Link> {
        std::iter::successors(self.links.get(node.first as usize), |link| {
            self.links.get(link.next as usize)
        })
    }

    fn connect(&mut self, i: usize, previous: Option<&Self>) {
        // Append in learned order, including both directions of a self-loop.
        // At most 2 * NETWORK_EDGE_LIMIT links fit well below this sentinel.
        const END: u32 = u32::MAX;
        let edge = &self.edges[i];
        let raw = edge.owner.raw();
        let learned = previous.is_none_or(|old| edge.order > old.next_order);
        self.maximum_node_len = self.maximum_node_len.max(raw.u.len()).max(raw.v.len());
        for (from, back, p) in [
            (raw.u.as_str(), false, raw.pts[0]),
            (raw.v.as_str(), true, *raw.pts.last().unwrap()),
        ] {
            let at = self.links.len() as u32;
            let node = if let Some(node) = self.nodes.get_mut(from) {
                node
            } else {
                let (name, point) = match previous.and_then(|old| old.nodes.get_key_value(from)) {
                    Some((key, prior)) => (Arc::clone(key), prior.at),
                    None => (Arc::from(from), p),
                };
                self.nodes.entry(name).or_insert(Node { at: point, first: at, last: END })
            };
            if learned {
                node.at = p;
            }
            if node.last != END {
                self.links[node.last as usize].next = at;
            }
            self.links.push(Link { edge: i, back, next: END });
            node.last = at;
        }
        self.index.insert(edge.owner.key(), i);
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes+self.candidates.borrow().memory.as_ref().map_or(0,GraphMemory::bytes)
    }
    /// Maximum semantic scratch size; actual retained demand is reported by
    /// retained_bytes(), including its separate pre-allocation Graph loan.
    /// Network owns the actual checked WalkEdge Arcs behind these private indices.
    pub const fn candidate_storage_bytes()->usize{
        CANDIDATE_LIMIT*std::mem::size_of::<CandidateIndex>()
    }
    pub fn valid(&self, drive: &DriveGraph, walk: &WalkGraph) -> bool {
        drive.owns_identity(&self.drive)
            && walk.owns_identity(&self.walk)
            && drive.count() == self.drive_count
            && walk.count() == self.walk_count
            && drive.edges().len() == self.drive_len
            && walk.edges().len() == self.walk_len
    }
    fn nearest(
        &self,
        at: Point,
        radius: f64,
        foot: bool,
        level: Option<i32>,
        near: &mut impl Nearby,
    ) -> Result<Option<Hit>, NetworkError> {
        let mut best: Option<Hit> = None;
        let mut error = None;
        let mut count = 0;
        near.drive(at, radius, &mut |e| {
            count += 1;
            if count > CANDIDATE_LIMIT {
                error = Some(NetworkError::Limit("police nearby edges"));
                return;
            }
            let Some(&i) = self.index.get(&Key::Drive(e.serial())) else {
                error = Some(NetworkError::Invalid("foreign police nearby street"));
                return;
            };
            let Owner::Drive(own) = &self.edges[i].owner else {
                unreachable!()
            };
            if !Arc::ptr_eq(own, e) || e.refs() == 0 {
                error = Some(NetworkError::Invalid("foreign police nearby street"));
                return;
            }
            let line = self.edges[i].line();
            if let Err(e) = self.charge(line.pts().len()) {
                error = Some(e);
                return;
            }
            let p = project(line, at[0], at[1], 0., line.length());
            let d = p.d
                + if level.is_some_and(|l| !on_level(e.raw(), l)) {
                    15.
                } else {
                    0.
                };
            if p.d < radius && best.is_none_or(|b| d < b.d) {
                best = Some(Hit { edge: i, s: p.s, d })
            }
        })?;
        if let Some(e) = error.take() {
            return Err(e);
        }
        if foot {
            let mut candidates = self
                .candidates
                .try_borrow_mut()
                .map_err(|_| NetworkError::Invalid("reentrant police nearby query"))?;
            candidates.clear();
            let scanned=near.walk(at, radius, &mut |e| {
                count += 1;
                if count > CANDIDATE_LIMIT {
                    error = Some(NetworkError::Limit("police nearby edges"));
                    return;
                }
                if !drivable(e.raw()) {
                    return;
                }
                let Some(&i) = self.index.get(&Key::Walk(e.serial())) else {
                    error = Some(NetworkError::Invalid("foreign police nearby path"));
                    return;
                };
                let Owner::Walk(own) = &self.edges[i].owner else {
                    unreachable!()
                };
                if !Arc::ptr_eq(own, e) || e.refs() == 0 {
                    error = Some(NetworkError::Invalid("foreign police nearby path"));
                    return;
                }
                match CandidateIndex::try_from(i){
                    Ok(i)=>{if let Err(e)=candidates.push(i,&self.budget){error=Some(e);}},
                    Err(_)=>error=Some(NetworkError::Limit("police network candidate index")),
                }
            });
            if let Err(e)=scanned{candidates.clear();return Err(e);}
            if let Some(e) = error.take() {
                candidates.clear();
                return Err(e);
            }
            let evaluated=(||{for &i in candidates.iter() {
                let Owner::Walk(e)=&self.edges[usize::from(i)].owner else{unreachable!("checked walk candidate")};
                if self.beside_street(e, near)? {
                    continue;
                }
                self.charge(e.path().pts().len())?;
                let p = project(e.path(), at[0], at[1], 0., e.path().length());
                let d = p.d + 15.;
                if p.d < radius && best.is_none_or(|b| d < b.d) {
                    best = Some(Hit {
                        edge: usize::from(i),
                        s: p.s,
                        d,
                    })
                }
            }Ok::<(),NetworkError>(())})();
            candidates.clear();
            evaluated?;
        }
        if let Some(e) = error {
            return Err(e);
        }
        Ok(best)
    }
    pub fn speed_limit(
        &self,
        drive: &DriveGraph,
        walk: &WalkGraph,
        at: Point,
        near: &mut impl Nearby,
    ) -> Result<f64, NetworkError> {
        self.work.set(0);
        point(at)?;
        if !self.valid(drive, walk) {
            return Err(NetworkError::Invalid("stale police network"));
        }
        let hit = self.nearest(at, 40., false, None, near)?;
        Ok(crate::lane_assist::speed_limit(
            hit.map(|h| self.edges[h.edge].owner.raw()),
        ))
    }
    pub fn roadside(
        &self,
        drive: &DriveGraph,
        walk: &WalkGraph,
        at: Point,
        foot: bool,
        level: i32,
        near: &mut impl Nearby,
    ) -> Result<Option<Point>, NetworkError> {
        self.work.set(0);
        point(at)?;
        if !self.valid(drive, walk) {
            return Err(NetworkError::Invalid("stale police network"));
        }
        let mut best = None;
        let mut best_d = 80.;
        let mut error = None;
        let mut count = 0;
        near.drive(at, 80., &mut |e| {
            count += 1;
            if count > CANDIDATE_LIMIT {
                error = Some(NetworkError::Limit("police roadside edges"));
                return;
            }
            if !drive.owns_edge(e) || e.refs() == 0 {
                error = Some(NetworkError::Invalid("foreign police roadside street"));
                return;
            }
            if let Err(e) = self.charge(e.path().pts().len()) {
                error = Some(e);
                return;
            }
            let p = project(e.path(), at[0], at[1], 0., e.path().length());
            let d = p.d + if on_level(e.raw(), level) { 0. } else { 15. };
            if d < best_d {
                let q = e.path().at(p.s);
                best = Some([q.x, q.y]);
                best_d = d;
            }
        })?;
        if foot && level == 0 {
            let mut candidates = self
                .candidates
                .try_borrow_mut()
                .map_err(|_| NetworkError::Invalid("reentrant police roadside query"))?;
            candidates.clear();
            let scanned=near.walk(at, 80., &mut |e| {
                count += 1;
                if count > CANDIDATE_LIMIT {
                    error = Some(NetworkError::Limit("police roadside edges"));
                    return;
                }
                if !walk.owns_edge(e) || e.refs() == 0 {
                    error = Some(NetworkError::Invalid("foreign police roadside path"));
                    return;
                }
                if drivable(e.raw()) {
                    let Some(&i)=self.index.get(&Key::Walk(e.serial()))else{
                        error=Some(NetworkError::Invalid("foreign police roadside path"));return;
                    };
                    if !matches!(&self.edges[i].owner,Owner::Walk(own) if Arc::ptr_eq(own,e)){
                        error=Some(NetworkError::Invalid("foreign police roadside path"));return;
                    }
                    match CandidateIndex::try_from(i){
                        Ok(i)=>{if let Err(e)=candidates.push(i,&self.budget){error=Some(e);}},
                        Err(_)=>error=Some(NetworkError::Limit("police network candidate index")),
                    }
                }
            });
            if let Err(e)=scanned{candidates.clear();return Err(e);}
            if let Some(e) = error.take() {
                candidates.clear();
                return Err(e);
            }
            let evaluated=(||{for &i in candidates.iter() {
                let Owner::Walk(e)=&self.edges[usize::from(i)].owner else{unreachable!("checked walk candidate")};
                self.charge(e.path().pts().len())?;
                let p = project(e.path(), at[0], at[1], 0., e.path().length());
                if p.d + 15. < best_d && !self.beside_street(e, near)? {
                    let q = e.path().at(p.s);
                    best = Some([q.x, q.y]);
                    best_d = p.d + 15.;
                }
            }Ok::<(),NetworkError>(())})();
            candidates.clear();
            evaluated?;
        }
        if let Some(e) = error {
            return Err(e);
        }
        Ok(best)
    }
    pub fn route(
        &self,
        drive: &DriveGraph,
        walk: &WalkGraph,
        from: Point,
        to: Point,
        levels: Option<[i32; 2]>,
        near: &mut impl Nearby,
    ) -> Result<Option<Way>, NetworkError> {
        self.route_with_foot(drive, walk, from, to, true, levels, near)
    }
    /// Source emergency callers may retry using roads only. This policy is
    /// applied to the actual query; no endpoint-only path cache is consulted.
    #[allow(clippy::too_many_arguments)]
    pub fn route_with_foot(
        &self,
        drive: &DriveGraph,
        walk: &WalkGraph,
        from: Point,
        to: Point,
        allow_foot: bool,
        levels: Option<[i32; 2]>,
        near: &mut impl Nearby,
    ) -> Result<Option<Way>, NetworkError> {
        self.work.set(0);
        point(from)?;
        point(to)?;
        if !self.valid(drive, walk) {
            return Err(NetworkError::Invalid("stale police network"));
        }
        if allow_foot && let Some(way) = self.way(drive.budget(), from, to, true, levels, near)? {
            return Ok(Some(way));
        }
        self.way(drive.budget(), from, to, false, levels, near)
    }
    fn way(
        &self,
        budget: &GraphBudget,
        from: Point,
        to: Point,
        foot: bool,
        levels: Option<[i32; 2]>,
        near: &mut impl Nearby,
    ) -> Result<Option<Way>, NetworkError> {
        let a = self.nearest(from, super::ROUTE_ENDPOINT_RADIUS, foot, levels.map(|v| v[0]), near)?;
        let b = self.nearest(to, super::ROUTE_ENDPOINT_RADIUS, foot, levels.map(|v| v[1]), near)?;
        let (Some(a), Some(b)) = (a, b) else {
            return Ok(None);
        };
        let limits = SearchLimits {
            nodes: 40_002,
            heap_entries: 80_004,
            bytes: 12 * 1024 * 1024,
            line_points: 8192,
            route_plan: 20_002,
            route_transitions: 0,
        };
        let mut scratch = Scratch::new_actual(budget, limits)?;
        let ea = &self.edges[a.edge];
        let eb = &self.edges[b.edge];
        let same = a.edge == b.edge;
        let twin = match (&ea.owner, &eb.owner) {
            (Owner::Drive(a), Owner::Drive(b)) => a.twin() == Some(b.serial()),
            _ => false,
        };
        let mut pieces: Vec<(usize, f64, f64)> = Vec::new();
        if same || twin {
            scratch.stage(4*std::mem::size_of::<(usize,f64,f64)>())?;
            pieces.push((
                a.edge,
                a.s,
                if same { b.s } else { ea.line().length() - b.s },
            ));
        } else {
            struct State<'a> {
                cost: f64,
                prev: Option<&'a Link>,
            }
            let mut states: HashMap<&str, State> = HashMap::new();
            let mut heap = Heap::default();
            for (key, cost) in [
                (&ea.owner.raw().u, a.s),
                (&ea.owner.raw().v, ea.line().length() - a.s),
            ] {
                let key = key.as_str();
                if !states.contains_key(key) { scratch.borrow_node(states.len(), key)?; }
                states.insert(key, State { cost, prev: None });
                heap.push(cost, key, &mut scratch)?;
            }
            let mut end = None;
            for _ in 0..if foot { 20_000 } else { 6000 } {
                let Some((f, n)) = heap.pop() else { break };
                let Some(state) = states.get(n) else {
                    continue;
                };
                let gn = state.cost;
                let Some(node) = self.nodes.get(n) else {
                    continue;
                };
                if f > gn + (to[0] - node.at[0]).hypot(to[1] - node.at[1]) + 1e-6 {
                    continue;
                }
                if n == eb.owner.raw().u || n == eb.owner.raw().v {
                    end = Some(n);
                    break;
                }
                for link in self.adjacent(node) {
                    self.charge(1)?;
                    let edge = &self.edges[link.edge];
                    if edge.foot() && !foot {
                        continue;
                    }
                    let weight = if edge.pavement_complete {
                        edge.cost()
                    } else if let Owner::Walk(e) = &edge.owner {
                        // A sync-only missing neighbor cannot turn into a cheap path.
                        if self.beside_street(e, near)? { 10. } else { 3. }
                    } else { unreachable!() };
                    let cost = gn + edge.line().length() * weight;
                    let key = edge.target(link.back);
                    if states.get(key).is_some_and(|s| cost >= s.cost) {
                        continue;
                    }
                    if !states.contains_key(key) { scratch.borrow_node(states.len(), key)?; }
                    states.insert(
                        key,
                        State {
                            cost,
                            prev: Some(link),
                        },
                    );
                    if let Some(next) = self.nodes.get(key) {
                        heap.push(
                            cost + (to[0] - next.at[0]).hypot(to[1] - next.at[1]),
                            key,
                            &mut scratch,
                        )?;
                    }
                }
            }
            let Some(end) = end else { return Ok(None) };
            let mut first = end;
            let mut chain = Vec::new();
            while let Some(link) = states.get(first).and_then(|s| s.prev) {
                if chain.len() >= limits.route_plan {
                    return Err(NetworkError::Limit("police route backtrace"));
                }
                let raw = self.edges[link.edge].owner.raw();
                first = if link.back {
                    raw.v.as_str()
                } else {
                    raw.u.as_str()
                };
                scratch.stage(4*std::mem::size_of::<Link>())?;
                chain.push(link);
            }
            scratch.stage(4*std::mem::size_of::<(usize,f64,f64)>())?;
            pieces.push((
                a.edge,
                a.s,
                if first == ea.owner.raw().u {
                    0.
                } else {
                    ea.line().length()
                },
            ));
            for link in chain.iter().rev() {
                let line = self.edges[link.edge].line();
                scratch.stage(4*std::mem::size_of::<(usize,f64,f64)>())?;
                pieces.push((
                    link.edge,
                    if link.back { line.length() } else { 0. },
                    if link.back { 0. } else { line.length() },
                ));
            }
            scratch.stage(4*std::mem::size_of::<(usize,f64,f64)>())?;
            pieces.push((
                b.edge,
                if end == eb.owner.raw().u {
                    0.
                } else {
                    eb.line().length()
                },
                b.s,
            ));
        }
        scratch.output(1)?;
        let mut pts = vec![from];
        let mut spans = Vec::new();
        let mut owners = Vec::new();
        for (i, s0, s1) in pieces {
            let edge = &self.edges[i];
            // Same strict slice inequalities/order as slice_path, counted before
            // allocating its real temporary or growing the result. Account the
            // additional read pass in the existing query-work meter.
            self.charge(edge.line().pts().len())?;
            let more_count=2+edge.line().cum().iter().filter(|&&s|if s1>=s0{s>s0&&s<s1}else{s<s0&&s>s1}).count();
            if pts.len().checked_add(more_count).is_none_or(|n|n>=limits.line_points){return Err(NetworkError::Limit("police route points"));}
            scratch.slice(more_count)?;
            scratch.output(pts.len()+more_count+1)?;
            scratch.stage(4*(std::mem::size_of::<Owner>()+std::mem::size_of::<(usize,usize)>()))?;
            let more = slice_path(edge.line(), s0, s1);
            if pts
                .len()
                .checked_add(more.len())
                .is_none_or(|n| n >= limits.line_points)
            {
                return Err(NetworkError::Limit("police route points"));
            }
            if edge.foot() && !more.is_empty() {
                spans.push((pts.len(), pts.len() + more.len() - 1));
            }
            pts.extend(more);
            owners.push(edge.owner.clone());
        }
        pts.push(to);
        let line = Polyline::new(pts)?;
        let foot:Vec<(f64,f64)> = spans
            .into_iter()
            .map(|(i, j)| (line.cum()[i], line.cum()[j]))
            .collect();
        let actual=std::mem::size_of::<Way>()+line.retained_bytes()-std::mem::size_of::<Polyline>()
            +foot.capacity()*std::mem::size_of::<(f64,f64)>()+owners.capacity()*std::mem::size_of::<Owner>();
        scratch.validate_output(&line,&[],owners.len(),actual)?;
        let allocation = scratch.finish(&line, &[], owners.len())?;
        Ok(Some(Way {
            line,
            foot,
            owners,
            drive: self.drive.clone(),
            walk: self.walk.clone(),
            _allocation: allocation,
        }))
    }
}
