//! Exact src/tours.ts walkRoute, reusing the existing Source heap tie order and
//! Graph-budgeted search scratch. Route intent never moves a person itself.
use super::super::*;
use crate::network::GraphMemory;
use crate::routing::{Heap, Scratch, SearchLimits};
use std::collections::HashMap;
#[derive(Debug)]
pub(super) struct Leg {
    pub edge: Arc<WalkEdge>,
    pub forward: bool,
}
pub(super) struct Route {
    pub forward: bool,
    pub legs: Vec<Leg>,
    pub head: usize,
    _memory: GraphMemory,
}
impl Route {
    pub fn remaining(&self) -> usize {
        self.legs.len() - self.head
    }
    pub fn turn(&mut self, person: &mut Person) -> bool {
        let node = if person.station > person.edge.path().length() / 2. {
            &person.edge.raw().v
        } else {
            &person.edge.raw().u
        };
        let Some(next) = self.legs.get(self.head) else {
            return false;
        };
        if (if next.forward {
            &next.edge.raw().u
        } else {
            &next.edge.raw().v
        }) != node
        {
            return false;
        }
        person.edge = next.edge.clone();
        person.forward = next.forward;
        person.station = if next.forward {
            0.
        } else {
            next.edge.path().length()
        };
        person.dodge = 0.;
        person.dodge_to = 0.;
        person.stuck = 0.;
        self.head += 1;
        true
    }
}
struct Node {
    cost: f64,
    at: [f64; 2],
    parent: Option<Arc<str>>,
    edge: Arc<WalkEdge>,
    forward: bool,
}
#[allow(
    clippy::too_many_arguments,
    reason = "same Source endpoint/parent relax with prepaid scratch"
)]
fn relax(
    states: &mut HashMap<Arc<str>, Node>,
    heap: &mut Heap,
    scratch: &mut Scratch,
    node: &str,
    cost: f64,
    at: [f64; 2],
    parent: Option<Arc<str>>,
    edge: &Arc<WalkEdge>,
    forward: bool,
    goal: [f64; 2],
) -> Result<(), Error> {
    if states.get(node).is_some_and(|old| cost >= old.cost) {
        return Ok(());
    }
    let key = if let Some((key, _)) = states.get_key_value(node) {
        key.clone()
    } else {
        scratch.node(states.len(), node)?
    };
    states.insert(
        key.clone(),
        Node {
            cost,
            at,
            parent,
            edge: edge.clone(),
            forward,
        },
    );
    heap.push(
        cost + distance(goal[0] - at[0], goal[1] - at[1]),
        key,
        scratch,
    )
}
pub(super) fn find(
    crowd: &mut Crowd,
    graph: &WalkGraph,
    env: &dyn Environment,
    from: &Spot,
    to: &Spot,
    work: &mut usize,
    max: usize,
) -> Result<Option<Route>, Error> {
    let remaining = max - *work;
    let q = Queries::new(env, remaining);
    let result = find_inner(crowd, graph, &q, from, to);
    *work += remaining - q.left.get();
    if let Some(e) = q.fault.get() {
        Err(e)
    } else {
        result
    }
}
fn find_inner(
    crowd: &mut Crowd,
    graph: &WalkGraph,
    q: &Queries<'_>,
    from: &Spot,
    to: &Spot,
) -> Result<Option<Route>, Error> {
    if !graph.owns_edge(&from.edge) || !graph.owns_edge(&to.edge) {
        return Err(Error::Invalid("foreign tour route endpoints"));
    }
    let mut scratch = Scratch::new_actual(
        graph.budget(),
        SearchLimits {
            nodes: 2 * graph.edges().len() + 2,
            heap_entries: 2 * graph.edges().len() + 2,
            bytes: 32 * 1024 * 1024,
            line_points: 0,
            route_plan: 6002,
            route_transitions: 0,
        },
    )?;
    if Arc::ptr_eq(&from.edge, &to.edge) {
        let memory = graph
            .budget()
            .reserve_memory(std::mem::size_of::<Route>() + 64)?;
        return Ok(Some(Route {
            forward: to.station >= from.station,
            legs: Vec::new(),
            head: 0,
            _memory: memory,
        }));
    }
    let target = to.edge.path().at(to.station);
    let goal = [target.x, target.y];
    let mut states = HashMap::new();
    let mut heap = Heap::default();
    let raw = from.edge.raw();
    let pts = from.edge.path().pts();
    relax(
        &mut states,
        &mut heap,
        &mut scratch,
        &raw.u,
        from.station,
        pts[0],
        None,
        &from.edge,
        false,
        goal,
    )?;
    relax(
        &mut states,
        &mut heap,
        &mut scratch,
        &raw.v,
        from.edge.path().length() - from.station,
        pts[pts.len() - 1],
        None,
        &from.edge,
        true,
        goal,
    )?;
    let mut end = None;
    let mut end_forward = true;
    let mut best = f64::INFINITY;
    for _ in 0..6000 {
        if !q.charge() {
            break;
        }
        let Some((score, node)) = heap.pop() else {
            break;
        };
        if score >= best {
            break;
        }
        let current = states
            .get(node.as_ref())
            .ok_or(Error::Invalid("tour route current node"))?;
        let cost = current.cost;
        let at = current.at;
        if score > cost + distance(goal[0] - at[0], goal[1] - at[1]) + 1e-5 {
            continue;
        }
        if node.as_ref() == to.edge.raw().u && cost + to.station < best {
            best = cost + to.station;
            end = Some(node.clone());
            end_forward = true;
        }
        if node.as_ref() == to.edge.raw().v && cost + to.edge.path().length() - to.station < best {
            best = cost + to.edge.path().length() - to.station;
            end = Some(node.clone());
            end_forward = false;
        }
        for (edge, forward) in graph.adjacent(&node) {
            if !q.charge() {
                break;
            }
            if Arc::ptr_eq(edge, &to.edge) || crowd.indoor(q, edge, false) {
                continue;
            }
            let pts = edge.path().pts();
            let next = if *forward {
                &edge.raw().v
            } else {
                &edge.raw().u
            };
            relax(
                &mut states,
                &mut heap,
                &mut scratch,
                next,
                cost + edge.path().length() * if edge.side() > 0. { 1.08 } else { 1. },
                if *forward { pts[pts.len() - 1] } else { pts[0] },
                Some(node.clone()),
                edge,
                *forward,
                goal,
            )?;
        }
    }
    if let Some(error) = q.fault.get() {
        return Err(error);
    }
    let Some(mut node) = end else {
        return Ok(None);
    };
    let capacity = states.len().min(6002);
    let memory = graph.budget().reserve_memory(
        std::mem::size_of::<Route>() + capacity * std::mem::size_of::<Leg>() + 64,
    )?;
    let mut legs = Vec::new();
    legs.try_reserve_exact(capacity)
        .map_err(|_| Error::Limit("tour route legs"))?;
    if legs.capacity() > capacity {
        return Err(Error::Limit("tour route actual capacity"));
    }
    legs.push(Leg {
        edge: to.edge.clone(),
        forward: end_forward,
    });
    loop {
        let step = states
            .get(node.as_ref())
            .ok_or(Error::Invalid("tour route parent"))?;
        let Some(parent) = &step.parent else {
            legs.reverse();
            return Ok(Some(Route {
                forward: step.forward,
                legs,
                head: 0,
                _memory: memory,
            }));
        };
        if legs.len() == capacity {
            return Err(Error::Limit("tour route reconstruction"));
        }
        legs.push(Leg {
            edge: step.edge.clone(),
            forward: step.forward,
        });
        node = parent.clone();
    }
}
