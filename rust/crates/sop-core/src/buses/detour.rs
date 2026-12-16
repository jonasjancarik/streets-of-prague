//! Source BusRun.round, over genuine graph edges. One retained work area is
//! shared serially by Traffic; no movement, random draws or query-time allocation.
use super::{ OFF, PLAN_CAP};
use crate::network::{
    DriveEdge, DriveGraph, DriveGraphIdentity, GraphMemory, NetworkError, Polyline,
};
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, VecDeque, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    mem::size_of,
    sync::Arc,
};
const NODES: usize = 4096;
const OPEN: usize = 8192;
const WORK: usize = 2_000_000;
#[derive(Debug)]
struct Node {
    edge: Arc<DriveEdge>,
    cost: f64,
    via: Option<usize>,
}
#[derive(Clone, Copy, Debug)]
struct Entry {
    cost: f64,
    node: usize,
    order: usize,
}
impl PartialEq for Entry {
    fn eq(&self, o: &Self) -> bool {
        self.cost == o.cost && self.order == o.order
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Entry {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost
            .total_cmp(&self.cost)
            .then_with(|| o.order.cmp(&self.order))
    }
}
#[derive(Debug)]
pub struct Detour {
    owner: DriveGraphIdentity,
    nodes: Vec<Node>,
    index: Vec<Option<usize>>,
    open: BinaryHeap<Entry>,
    way: Vec<Arc<DriveEdge>>,
    sequence: usize,
    work: usize,
    _memory: GraphMemory,
}
impl Detour {
    pub fn new(graph: &DriveGraph) -> Result<Self, NetworkError> {
        let memory = graph.budget().reserve_memory(
            size_of::<Self>()
                + NODES * size_of::<Node>()
                + NODES * 2 * size_of::<Option<usize>>()
                + OPEN * size_of::<Entry>()
                + PLAN_CAP * size_of::<Arc<DriveEdge>>(),
        )?;
        Ok(Self {
            owner: graph.identity(),
            nodes: Vec::with_capacity(NODES),
            index: vec![None; NODES * 2],
            open: BinaryHeap::with_capacity(OPEN),
            way: Vec::with_capacity(PLAN_CAP),
            sequence: 0,
            work: 0,
            _memory: memory,
        })
    }
    fn charge(&mut self, n: usize) -> Result<(), NetworkError> {
        self.work = self
            .work
            .checked_add(n)
            .filter(|n| *n <= WORK)
            .ok_or(NetworkError::Limit("bus detour work"))?;
        Ok(())
    }
    fn slot(&self, key: &str) -> Result<(usize, Option<usize>), NetworkError> {
        let mut h = DefaultHasher::new();
        key.hash(&mut h);
        let start = h.finish() as usize & (self.index.len() - 1);
        for offset in 0..self.index.len() {
            let slot = (start + offset) & (self.index.len() - 1);
            match self.index[slot] {
                None => return Ok((slot, None)),
                Some(n) if self.nodes[n].edge.raw().v == key => return Ok((slot, Some(n))),
                _ => {}
            }
        }
        Err(NetworkError::Limit("bus detour index"))
    }
    fn push(&mut self, cost: f64, node: usize) -> Result<(), NetworkError> {
        if self.open.len() == OPEN {
            return Err(NetworkError::Limit("bus detour queue"));
        }
        self.open.push(Entry {
            cost,
            node,
            order: self.sequence,
        });
        self.sequence += 1;
        Ok(())
    }
    fn clear(&mut self) {
        self.nodes.clear();
        self.index.fill(None);
        self.open.clear();
        self.way.clear();
        self.sequence = 0;
        self.work = 0;
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn find(
        &mut self,
        g: &DriveGraph,
        e: &DriveEdge,
        path: &Polyline,
        ahead: f64,
        plan: &mut VecDeque<Arc<DriveEdge>>,
        back: &mut f64,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        self.clear();
        let result = self.search(g, e, path, ahead, plan, back, ready);
        // Only the genuine returned path remains pinned, never the visited cohort.
        self.clear();
        result
    }
    #[allow(clippy::too_many_arguments)]
    fn search(
        &mut self,
        g: &DriveGraph,
        e: &DriveEdge,
        path: &Polyline,
        ahead: f64,
        plan: &mut VecDeque<Arc<DriveEdge>>,
        back: &mut f64,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        if !g.owns_identity(&self.owner) || !g.owns_edge(e) {
            return Err(NetworkError::Invalid("bus detour graph owner"));
        }
        let start = g
            .get(&e.raw().id)
            .filter(|edge| std::ptr::eq(edge.as_ref(), e))
            .ok_or(NetworkError::Invalid("bus detour actual start edge"))?;
        self.nodes.push(Node {
            edge: start.clone(),
            cost: 0.,
            via: None,
        });
        let (slot, _) = self.slot(&e.raw().v)?;
        self.index[slot] = Some(0);
        self.push(0., 0)?;
        while let Some(entry) = self.open.pop() {
            self.charge(1)?;
            if entry.cost > self.nodes[entry.node].cost {
                continue;
            }
            let key_edge = self.nodes[entry.node].edge.clone();
            let node = &key_edge.raw().v;
            ready(&key_edge)?;
            for f in g.outgoing(node) {
                self.charge(1)?;
                if node == &e.raw().v && Some(f.serial()) == e.twin() && g.outgoing(node).len() > 1
                {
                    continue;
                }
                let len = f.path().length();
                let p = f.path().at(8f64.min(len));
                let q = f.path().at(len);
                let span = path.window(ahead + 10., ahead + 3500.);
                self.charge(span.cost())?;
                let first = span.bus_projection(p.x, p.y);
                if first.d < OFF && len > 12. && (path.at(first.s).ang - p.ang).cos() > 0.7 {
                    let span = path.window(first.s, first.s + len + 60.);
                    self.charge(span.cost())?;
                    let last = span.bus_projection(q.x, q.y);
                    if last.d < OFF && last.s > first.s + len / 2. {
                        self.way.push(f.clone());
                        let mut at = entry.node;
                        while at != 0 {
                            if self.way.len() == PLAN_CAP {
                                return Err(NetworkError::Limit("bus detour path"));
                            }
                            self.way.push(self.nodes[at].edge.clone());
                            at = self.nodes[at]
                                .via
                                .ok_or(NetworkError::Invalid("bus detour predecessor"))?;
                        }
                        self.way.reverse();
                        let first = self.way[0].clone();
                        plan.clear();
                        for edge in self.way.iter().skip(1) {
                            plan.push_back(edge.clone());
                        }
                        *back = last.s;
                        return Ok(Some(first));
                    }
                }
                let next = entry.cost + len;
                if next > 2500. {
                    continue;
                }
                let (slot, old) = self.slot(&f.raw().v)?;
                let index = if let Some(index) = old {
                    if next >= self.nodes[index].cost {
                        continue;
                    }
                    self.nodes[index] = Node {
                        edge: f.clone(),
                        cost: next,
                        via: Some(entry.node),
                    };
                    index
                } else {
                    if self.nodes.len() == NODES {
                        return Err(NetworkError::Limit("bus detour nodes"));
                    }
                    let index = self.nodes.len();
                    self.nodes.push(Node {
                        edge: f.clone(),
                        cost: next,
                        via: Some(entry.node),
                    });
                    self.index[slot] = Some(index);
                    index
                };
                self.push(next, index)?;
            }
        }
        Ok(None)
    }
}
