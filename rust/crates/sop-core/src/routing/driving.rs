use super::*;
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}
#[derive(Debug)]
pub struct DriveWay {
    edges: Vec<Arc<DriveEdge>>,
    line: Polyline,
    levels: Vec<i32>,
    turns: Vec<Turn>,
    reached: bool,
    _allocation: crate::network::OwnedAllocation,
}
impl DriveWay {
    pub fn edges(&self) -> &[Arc<DriveEdge>] {
        &self.edges
    }
    pub fn line(&self) -> &Polyline {
        &self.line
    }
    pub fn levels(&self) -> &[i32] {
        &self.levels
    }
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }
    pub fn reached(&self) -> bool {
        self.reached
    }
}
fn end_ang(e: &DriveEdge) -> f64 {
    *e.path().angs().last().unwrap()
}
fn start_ang(e: &DriveEdge) -> f64 {
    e.path().angs()[1.min(e.path().angs().len() - 1)]
}
fn turn_cost(from: &DriveEdge, end: f64, to: &DriveEdge) -> f64 {
    if Some(to.serial()) == from.twin() {
        30.
    } else if turn_of(end, start_ang(to)).abs() > 0.6 {
        3.
    } else {
        0.
    }
}
pub fn turn_at(g: &DriveGraph, e: &DriveEdge, f: &DriveEdge) -> Option<TurnKind> {
    if Some(f.serial()) == e.twin() {
        return Some(TurnKind::Back);
    }
    let mut opts = g
        .outgoing(&e.raw().v)
        .iter()
        .filter(|o| Some(o.serial()) != e.twin());
    let first = opts.next()?;
    let end = e.path().at(e.path().length()).ang;
    let ang = |o: &DriveEdge| turn_of(end, o.path().at(8_f64.min(o.path().length())).ang);
    let mut straight = first;
    let mut count = 1;
    for o in opts {
        count += 1;
        if ang(o).abs() < ang(straight).abs() {
            straight = o;
        }
    }
    if count <= 1 {
        return None;
    }
    let tf = ang(f);
    if tf.abs() >= 0.6 {
        return Some(if tf > 0. {
            TurnKind::Left
        } else {
            TurnKind::Right
        });
    }
    if straight.serial() == f.serial() {
        None
    } else {
        Some(if tf > ang(straight) {
            TurnKind::KeepLeft
        } else {
            TurnKind::KeepRight
        })
    }
}
#[derive(Debug)]
struct Node {
    cost: f64,
    guess: f64,
    prev: Option<Arc<DriveEdge>>,
}
struct Best {
    cost: f64,
    node: Option<Arc<str>>,
    edge: Arc<DriveEdge>,
    s: f64,
}
fn reach(
    nodes: &mut HashMap<Arc<str>, Node>,
    heap: &mut Heap,
    scratch: &mut Scratch,
    e: &Arc<DriveEdge>,
    cost: f64,
    goal: Point,
    prev: Option<Arc<DriveEdge>>,
) -> Result<f64, NetworkError> {
    let p = e.raw().pts.last().unwrap();
    let h = distance(goal[0] - p[0], goal[1] - p[1]);
    let key = if let Some((key, _)) = nodes.get_key_value(e.raw().v.as_str()) {
        key.clone()
    } else {
        scratch.node(nodes.len(), &e.raw().v)?
    };
    nodes.insert(
        key.clone(),
        Node {
            cost,
            guess: h / 17.,
            prev,
        },
    );
    heap.push(cost + h / 17., key, scratch)?;
    Ok(cost + h / 4.5)
}
pub fn find_way(
    g: &DriveGraph,
    near: &mut impl FnMut(Point, f64) -> Vec<Arc<DriveEdge>>,
    from: Driver,
    goal: Point,
    limits: SearchLimits,
) -> Result<Option<DriveWay>, NetworkError> {
    find_way_owned(g, near, from, goal, limits, false)
}
/// Same Source UI search with incremental owned-byte admission. The provider
/// prepays its returned reference Vec before cloning. Search/layout/output
/// storage is funded here before growth; choices and semantic limits are shared.
pub fn find_way_actual(
    g: &DriveGraph,
    near: &mut impl FnMut(Point, f64) -> Vec<Arc<DriveEdge>>,
    from: Driver,
    goal: Point,
    limits: SearchLimits,
) -> Result<Option<DriveWay>, NetworkError> {
    find_way_owned(g, near, from, goal, limits, true)
}
fn find_way_owned(
    g: &DriveGraph,
    near: &mut impl FnMut(Point, f64) -> Vec<Arc<DriveEdge>>,
    from: Driver,
    goal: Point,
    limits: SearchLimits,
    actual: bool,
) -> Result<Option<DriveWay>, NetworkError> {
    finite_point([from.x, from.y])?;
    finite_point(goal)?;
    if !from.h.is_finite() {
        return Err(NetworkError::Invalid("driving heading"));
    }
    let mut scratch = if actual { Scratch::new_actual(g.budget(), limits)? } else { Scratch::new(g.budget(), limits)? };
    let starts = near([from.x, from.y], 30.);
    if starts.len() > g.budget().limits().candidates {
        return Err(NetworkError::Limit("route start candidates"));
    }
    scratch.add(
        starts
            .len()
            .checked_mul(16)
            .ok_or(NetworkError::Limit("start candidates"))?,
    )?;
    let Some((start, start_hit)) = g.start_on(&starts, [from.x, from.y], from.h)? else {
        return Ok(None);
    };
    drop(starts);
    let (edges, s0, s1, reached) = {
        let ends = near(goal, 200.);
        if ends.len() > g.budget().limits().candidates {
            return Err(NetworkError::Limit("route end candidates"));
        }
        scratch.add(
            ends.len()
                .checked_mul(96)
                .ok_or(NetworkError::Limit("goal candidates"))?,
        )?;
        let mut projected = Vec::with_capacity(ends.len());
        let mut d0 = f64::INFINITY;
        for e in ends {
            if !g.owns_edge(&e) {
                return Err(NetworkError::Invalid("foreign goal edge"));
            }
            let p = project(e.path(), goal[0], goal[1], 0., e.path().length());
            d0 = d0.min(p.d);
            projected.push((e, p));
        }
        let mut by_node = HashMap::<String, Vec<(Arc<DriveEdge>, f64)>>::new();
        let mut best: Option<Best> = None;
        for (e, p) in projected {
            if d0 >= 200. || p.d > d0 + 12. {
                continue;
            }
            if Arc::ptr_eq(&e, &start) && p.s >= start_hit.s {
                let cost = (p.s - start_hit.s) / e.speed();
                if best.as_ref().is_none_or(|b| cost < b.cost) {
                    best = Some(Best {
                        cost,
                        node: None,
                        edge: e.clone(),
                        s: p.s,
                    });
                }
            }
            if !by_node.contains_key(&e.raw().u) {
                scratch.node(by_node.len(), &e.raw().u)?;
                by_node.insert(e.raw().u.clone(), Vec::new());
            }
            by_node.get_mut(&e.raw().u).unwrap().push((e, p.s));
        }
        let mut nodes = HashMap::new();
        let mut heap = Heap::default();
        let score = reach(
            &mut nodes,
            &mut heap,
            &mut scratch,
            &start,
            (start.path().length() - start_hit.s) / start.speed(),
            goal,
            None,
        )?;
        let mut end_node: Arc<str> = nodes
            .get_key_value(start.raw().v.as_str())
            .unwrap()
            .0
            .clone();
        let mut end_score = score;
        for _ in 0..40000 {
            let Some((f, n)) = heap.pop() else {
                break;
            };
            let node = nodes.get(n.as_ref()).unwrap();
            let c = node.cost;
            let guess = node.guess;
            let last = node.prev.clone().unwrap_or_else(|| start.clone());
            if f > c + guess + 1e-6 {
                continue;
            }
            if best.as_ref().is_some_and(|b| f >= b.cost) {
                break;
            }
            if by_node.is_empty() && f >= end_score {
                break;
            }
            let end = end_ang(&last);
            if let Some(targets) = by_node.get(n.as_ref()) {
                for (e, s) in targets {
                    let tc = c + s / e.speed() + turn_cost(&last, end, e);
                    if best.as_ref().is_none_or(|b| tc < b.cost) {
                        best = Some(Best {
                            cost: tc,
                            node: Some(n.clone()),
                            edge: e.clone(),
                            s: *s,
                        });
                    }
                }
            }
            let out = g.outgoing(n.as_ref());
            if out.len() > g.budget().limits().candidates {
                return Err(NetworkError::Limit("route adjacency"));
            }
            for e in out {
                let nc = c + e.path().length() / e.speed() + turn_cost(&last, end, e);
                if nodes.get(e.raw().v.as_str()).is_some_and(|v| nc >= v.cost) {
                    continue;
                }
                let score = reach(
                    &mut nodes,
                    &mut heap,
                    &mut scratch,
                    e,
                    nc,
                    goal,
                    Some(e.clone()),
                )?;
                if score < end_score {
                    end_node = nodes.get_key_value(e.raw().v.as_str()).unwrap().0.clone();
                    end_score = score;
                }
            }
        }
        let mut chain = |n: &Arc<str>| -> Result<Vec<Arc<DriveEdge>>, NetworkError> {
            let mut out = vec![];
            let mut k = n.clone();
            while k.as_ref() != start.raw().v {
                let Some(e) = nodes.get(k.as_ref()).and_then(|n| n.prev.clone()) else {
                    break;
                };
                if out.len() > 5000 {
                    break;
                }
                if out.len() + 1 >= limits.route_plan {
                    return Err(NetworkError::Limit("route chain"));
                }
                k = if let Some((k, _)) = nodes.get_key_value(e.raw().u.as_str()) { k.clone() } else {
                    if actual { scratch.stage(e.raw().u.len()+2*std::mem::size_of::<usize>())?; }
                    Arc::from(e.raw().u.as_str())
                };
                if actual { scratch.stage(4*std::mem::size_of::<Arc<DriveEdge>>())?; }
                out.push(e);
            }
            out.reverse();
            if actual { scratch.stage(4*std::mem::size_of::<Arc<DriveEdge>>())?; }
            out.insert(0, start.clone());
            Ok(out)
        };
        if let Some(best) = best {
            let edges = if let Some(n) = best.node {
                let mut edges = chain(&n)?;
                if actual { scratch.stage(4*std::mem::size_of::<Arc<DriveEdge>>())?; }
                edges.push(best.edge);
                edges
            } else {
                if actual { scratch.stage(4*std::mem::size_of::<Arc<DriveEdge>>())?; }
                vec![start.clone()]
            };
            (edges, start_hit.s, best.s, true)
        } else {
            let edges = chain(&end_node)?;
            let end = edges.last().unwrap().path().length();
            (edges, start_hit.s, end, false)
        }
    };
    let (line, levels, turns) = lay(g, &edges, s0, s1, limits, &mut scratch)?;
    if actual {
        let bytes = std::mem::size_of::<DriveWay>() + line.retained_bytes()
            + levels.capacity()*std::mem::size_of::<i32>()
            + edges.capacity()*std::mem::size_of::<Arc<DriveEdge>>()
            + turns.capacity()*std::mem::size_of::<Turn>()
            + turns.iter().map(|t|t.onto.as_ref().map_or(0,String::capacity)).sum::<usize>();
        scratch.validate_output(&line, &turns, edges.len(), bytes)?;
    }
    let allocation = scratch.finish(&line, &turns, edges.len())?;
    Ok(Some(DriveWay {
        edges,
        line,
        levels,
        turns,
        reached,
        _allocation: allocation,
    }))
}
fn put(
    pts: &mut Vec<Point>,
    levels: &mut Vec<i32>,
    p: Point,
    level: i32,
    max: usize,
    scratch: &mut Scratch,
) -> Result<(), NetworkError> {
    if pts
        .last()
        .is_some_and(|q| (q[0] - p[0]).abs() < 1e-3 && (q[1] - p[1]).abs() < 1e-3)
    {
        return Ok(());
    }
    if scratch.actual.is_some() { scratch.output(pts.len()+1)?; }
    push_point(pts, p, max)?;
    levels.push(level);
    Ok(())
}
fn lay(
    g: &DriveGraph,
    edges: &[Arc<DriveEdge>],
    s0: f64,
    s1: f64,
    limits: SearchLimits,
    scratch: &mut Scratch,
) -> Result<(Polyline, Vec<i32>, Vec<Turn>), NetworkError> {
    let mut pts = vec![];
    let mut levels = vec![];
    let mut joins = vec![];
    let mut from = s0;
    for (i, e) in edges.iter().enumerate() {
        let next = edges.get(i + 1);
        let p = e.path();
        let trim = next.map_or(0., |f| junction_trim(e, f, false));
        let to = from.max(if next.is_some() {
            p.length() - trim
        } else {
            s1
        });
        let a = p.at(from);
        put(
            &mut pts,
            &mut levels,
            [a.x, a.y],
            level_on_lane(e, from).unwrap_or(0),
            limits.line_points,
            scratch,
        )?;
        for (k, point) in p.pts().iter().enumerate() {
            if p.cum()[k] > from && p.cum()[k] < to {
                put(
                    &mut pts,
                    &mut levels,
                    *point,
                    level_on_lane(e, p.cum()[k]).unwrap_or(0),
                    limits.line_points,
                    scratch,
                )?;
            }
        }
        let b = p.at(to);
        put(
            &mut pts,
            &mut levels,
            [b.x, b.y],
            level_on_lane(e, to).unwrap_or(0),
            limits.line_points,
            scratch,
        )?;
        if let Some(f) = next {
            if scratch.actual.is_some() {
                scratch.stage(4*std::mem::size_of::<usize>())?;
                // junction_curve always constructs exactly nine actual samples.
                scratch.slice(9)?;
            }
            joins.push(pts.len() - 1);
            for point in junction_curve(b, f.path().at(trim))?.pts() {
                put(
                    &mut pts,
                    &mut levels,
                    *point,
                    level_on_lane(e, to).unwrap_or(0),
                    limits.line_points,
                    scratch,
                )?;
            }
            from = trim;
        }
    }
    if pts.len() < 2 {
        let q = pts.first().copied().unwrap_or([0., 0.]);
        let level = levels.first().copied().unwrap_or(0);
        put(
            &mut pts,
            &mut levels,
            [q[0] + 0.01, q[1]],
            level,
            limits.line_points,
            scratch,
        )?;
    }
    let line = Polyline::new(pts)?;
    let mut turns: Vec<Turn> = vec![];
    let mut name_bytes = 0_usize;
    for (i, pair) in edges.windows(2).enumerate() {
        let Some(kind) = turn_at(g, &pair[0], &pair[1]) else {
            continue;
        };
        let at = line.cum()[joins[i].min(line.cum().len() - 1)];
        if turns
            .last()
            .is_some_and(|last| last.kind == kind && at - last.at < 25.)
        {
            continue;
        }
        let onto = pair[1]
            .raw()
            .name
            .as_ref()
            .filter(|s| !s.is_empty() && Some(*s) != pair[0].raw().name.as_ref());
        name_bytes = name_bytes
            .checked_add(onto.map_or(0, |s| s.len()))
            .filter(|n| *n <= limits.bytes)
            .ok_or(NetworkError::Limit("driving turn text"))?;
        if scratch.actual.is_some() {
            scratch.stage(4*std::mem::size_of::<Turn>()+2*onto.map_or(0,String::len))?;
        }
        turns.push(Turn {
            at,
            kind,
            onto: onto.cloned(),
        });
    }
    Ok((line, levels, turns))
}
