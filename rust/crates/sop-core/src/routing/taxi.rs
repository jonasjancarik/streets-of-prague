//! Passenger taxi routes (src/taxi.ts). The taxi remains a Traffic agent.
//! Search costs and ties differ from the player's directions search.
use super::*;
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct Stop {
    edge: Arc<DriveEdge>,
    station: f64,
}
impl Stop {
    pub fn edge(&self) -> &Arc<DriveEdge> {
        &self.edge
    }
    pub fn station(&self) -> f64 {
        self.station
    }
    pub fn left(&self, route: &Route) -> f64 {
        route.to(&self.edge, self.station)
    }
    pub fn point(&self) -> PathPoint {
        self.edge.path().at(self.station)
    }

    /// The caller supplies the original, ordered edgesNear(radius + 60) result.
    pub fn nearest(
        g: &DriveGraph,
        near: &[Arc<DriveEdge>],
        point: Point,
        radius: f64,
        street: bool,
    ) -> Result<Option<Self>, NetworkError> {
        finite_point(point)?;
        if !radius.is_finite() || radius <= 0. {
            return Err(NetworkError::Invalid("taxi radius"));
        }
        if near.len() > g.budget().limits().candidates {
            return Err(NetworkError::Limit("taxi candidates"));
        }
        let mut best = None;
        let mut distance = radius;
        for e in near {
            if !g.owns_edge(e) {
                return Err(NetworkError::Invalid("foreign taxi street"));
            }
            let raw = e.raw();
            let len = e.path().length();
            if len < 10.
                || raw.bridge
                || raw.tunnel
                || (street
                    && matches!(
                        raw.hw.as_str(),
                        "service" | "living_street" | "pedestrian" | "track"
                    ))
            {
                continue;
            }
            let p = project(e.path(), point[0], point[1], 0., len);
            if p.d < distance {
                distance = p.d;
                best = Some(Self {
                    edge: e.clone(),
                    station: p.s.max(4.).min(len - 3.),
                });
            }
        }
        Ok(best)
    }

    fn direct(&self, route: &Route, speed: f64) -> bool {
        if !Arc::ptr_eq(route.head(), &self.edge) {
            return false;
        }
        let current = &route.legs()[0];
        let (before, s) = if current.edge().is_some() {
            (0., route.station())
        } else {
            (current.end() - route.station(), route.legs()[1].start())
        };
        self.station >= s - 0.5 && can_stop(before + self.station - s, speed)
    }
}

fn can_stop(distance: f64, speed: f64) -> bool {
    distance.is_finite() && distance >= -0.5 && (distance > 5. || speed < 0.5)
}

/// A single reverse traversal for the booking, shared with the spawn predicate.
/// Borrowed node keys cannot outlive this exact street graph.
pub struct Pickup<'a> {
    stop: Stop,
    graph: &'a DriveGraph,
    reached: HashSet<&'a str>,
    _scratch: Scratch,
}

impl<'a> Pickup<'a> {
    pub fn new(
        graph: &'a DriveGraph,
        stop: Stop,
        limits: SearchLimits,
    ) -> Result<Self, NetworkError> {
        let target = graph
            .get(&stop.edge.raw().id)
            .filter(|e| Arc::ptr_eq(e, &stop.edge))
            .ok_or(NetworkError::Invalid("unloaded taxi pickup"))?;
        let mut scratch = Scratch::new_actual(graph.budget(), limits)?;
        let edges = graph.edges();
        // Source pickupNodes only needs predecessor membership. Chain edge
        // indices in reverse insertion order so a bucket scan sees Source
        // order. A hash collision never establishes reachability. No per-node
        // allocation, sorting or gameplay random draws.
        use std::hash::{BuildHasher, RandomState};
        scratch.add(
            edges.len().checked_mul(std::mem::size_of::<[usize; 2]>())
                .ok_or(NetworkError::Limit("taxi reach bytes"))?,
        )?;
        let hash = RandomState::new();
        // The target edge above proves the graph is nonempty.
        let bucket = |key: &str| hash.hash_one(key) as usize % edges.len();
        let mut heads = vec![usize::MAX; edges.len()];
        let mut next = vec![usize::MAX; edges.len()];
        for (i, edge) in edges.iter().enumerate().rev() {
            let slot = &mut heads[bucket(&edge.raw().v)];
            next[i] = std::mem::replace(slot, i);
        }
        let start = target.raw().u.as_str();
        if limits.nodes == 0 {
            return Err(NetworkError::Limit("taxi pickup nodes"));
        }
        scratch.add(160)?;
        let mut reached = HashSet::from([start]);
        let mut queue = vec![start];
        let mut at = 0;
        while at < queue.len() {
            let end = queue[at];
            let mut i = heads[bucket(end)];
            while i != usize::MAX {
                let edge = edges[i].raw();
                i = next[i];
                if edge.v != end {
                    continue;
                }
                let node = edge.u.as_str();
                if !reached.contains(node) {
                    if queue.len() >= limits.nodes {
                        return Err(NetworkError::Limit("taxi pickup nodes"));
                    }
                    scratch.add(160)?;
                    reached.insert(node);
                    queue.push(node);
                }
            }
            at += 1;
        }
        Ok(Self {
            graph,
            stop,
            reached,
            _scratch: scratch,
        })
    }

    pub fn accepts_spawn(&self, edge: &DriveEdge, station: f64) -> bool {
        self.graph.owns_edge(edge)
            && station.is_finite()
            && (self.reached.contains(edge.raw().v.as_str())
                || (std::ptr::eq(edge, self.stop.edge.as_ref())
                    && can_stop(self.stop.station - station, edge.speed() * 0.6)))
    }

    pub fn for_agent(
        &self,
        agent: &crate::traffic::Agent,
        walker: Point,
        height: Option<f64>,
    ) -> Result<Option<Stop>, NetworkError> {
        let route = agent.route();
        if !self.graph.owns_edge(route.head()) {
            return Err(NetworkError::Invalid("foreign taxi route"));
        }
        let v = agent.vehicle();
        let c = &v.car;
        if c.logical_key() != "taxi" || agent.hired() || agent.on_pavement() {
            return Ok(None);
        }
        let p = self.stop.point();
        if let Some(edge) = route.legs()[0].edge()
            && !edge.raw().bridge
            && !edge.raw().tunnel
            && agent.speed() < 0.5
            && distance(c.vx, c.vy) < 0.5
            && distance(c.x - walker[0], c.y - walker[1]) < 7.
            && distance(c.x - p.x, c.y - p.y) < 7.
            && v.support
                .height
                .zip(height)
                .is_none_or(|(a, b)| (a - b).abs() <= 3.)
        {
            return Ok(Some(Stop {
                edge: edge.clone(),
                station: route.station(),
            }));
        }
        Ok((self.stop.direct(route, agent.speed())
            || self.reached.contains(route.head().raw().v.as_str()))
        .then(|| self.stop.clone()))
    }
}

#[derive(Debug)]
pub struct Plan {
    from: Arc<DriveEdge>,
    station: f64,
    edges: Vec<Arc<DriveEdge>>,
    pub stop: Stop,
    pub reached: bool,
    _allocation: OwnedAllocation,
}

impl Plan {
    pub fn edges(&self) -> &[Arc<DriveEdge>] {
        &self.edges
    }
    pub fn follow(
        self,
        graph: &DriveGraph,
        route: &mut Route,
        choice: &mut RouteChoice<'_>,
    ) -> Result<(Stop, bool), NetworkError> {
        if !graph.owns_edge(&self.stop.edge)
            || !Arc::ptr_eq(route.head(), &self.from)
            || route.station() != self.station
        {
            return Err(NetworkError::Invalid("stale taxi plan"));
        }
        route.follow(graph, Some(self.edges), choice)?;
        Ok((self.stop, self.reached))
    }
}

struct Node {
    cost: f64,
    prev: Option<Arc<DriveEdge>>,
}

pub fn plan(
    graph: &DriveGraph,
    route: &Route,
    speed: f64,
    target: Option<Stop>,
    goal: Point,
    limits: SearchLimits,
) -> Result<Option<Plan>, NetworkError> {
    let from = route.head();
    if !graph.owns_edge(from)
        || !speed.is_finite()
        || target.as_ref().is_some_and(|s| !graph.owns_edge(&s.edge))
    {
        return Err(NetworkError::Invalid("taxi plan input"));
    }
    let mut scratch = Scratch::new_actual(graph.budget(), limits)?;
    if let Some(stop) = &target
        && stop.direct(route, speed)
    {
        return Ok(Some(Plan {
            from: from.clone(),
            station: route.station(),
            edges: Vec::new(),
            stop: stop.clone(),
            reached: true,
            _allocation: scratch.allocation,
        }));
    }
    let goal = target.as_ref().map_or(goal, |s| s.edge.raw().pts[0]);
    finite_point(goal)?;
    let start = scratch.node(0, &from.raw().v)?;
    let mut best = start.clone();
    let mut nearest = f64::INFINITY;
    let mut reached = false;
    let mut heap = Heap::default();
    heap.push(0., start.clone(), &mut scratch)?;
    let mut nodes = HashMap::from([(
        start.clone(),
        Node {
            cost: 0.,
            prev: None,
        },
    )]);
    for _ in 0..40_000 {
        let Some((cost, n)) = heap.pop() else {
            break;
        };
        let node = &nodes[&n];
        if cost > node.cost {
            continue;
        }
        if target
            .as_ref()
            .is_some_and(|s| s.edge.raw().u == n.as_ref())
        {
            best = n;
            reached = true;
            break;
        }
        let last = node.prev.as_ref().unwrap_or(from);
        let twin = last.twin();
        let p = last.raw().pts.last().unwrap();
        let d = distance(p[0] - goal[0], p[1] - goal[1]);
        if d < nearest {
            nearest = d;
            best = n.clone();
        }
        for e in graph.outgoing(&n) {
            let next = cost
                + e.path().length() / e.speed()
                + if Some(e.serial()) == twin { 30. } else { 0. };
            let key = match nodes.get_key_value(e.raw().v.as_str()) {
                Some((_, old)) if next >= old.cost => continue,
                Some((key, _)) => key.clone(),
                None => scratch.node(nodes.len(), &e.raw().v)?,
            };
            heap.push(next, key.clone(), &mut scratch)?;
            nodes.insert(
                key,
                Node {
                    cost: next,
                    prev: Some(e.clone()),
                },
            );
        }
    }
    let mut edges = Vec::new();
    let mut n = best.as_ref();
    while n != start.as_ref() {
        let e = nodes[n]
            .prev
            .as_ref()
            .ok_or(NetworkError::Invalid("taxi predecessor"))?;
        if edges.len() == 5000 {
            return Ok(None);
        }
        if edges.len() >= limits.route_plan {
            return Err(NetworkError::Limit("taxi route plan"));
        }
        scratch.stage(4 * std::mem::size_of::<Arc<DriveEdge>>())?;
        edges.push(e.clone());
        n = &e.raw().u;
    }
    edges.reverse();
    let stop = if let Some(stop) = target.filter(|_| reached) {
        if edges.len() >= limits.route_plan {
            return Err(NetworkError::Limit("taxi destination"));
        }
        scratch.stage(4 * std::mem::size_of::<Arc<DriveEdge>>())?;
        edges.push(stop.edge.clone());
        stop
    } else {
        let edge = edges.last().unwrap_or(from);
        Stop {
            edge: edge.clone(),
            station: edge.path().length() - 2.,
        }
    };
    drop(heap);
    drop(nodes);
    scratch.allocation.retain_owned(
        0,
        1024 + edges.capacity() * std::mem::size_of::<Arc<DriveEdge>>(),
    )?;
    Ok(Some(Plan {
        from: from.clone(),
        station: route.station(),
        edges,
        stop,
        reached,
        _allocation: scratch.allocation,
    }))
}

#[cfg(test)]
mod tests;
