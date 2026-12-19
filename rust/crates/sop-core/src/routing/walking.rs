use super::*;
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct WalkSpot {
    pub x: f64,
    pub y: f64,
    pub level: Option<i32>,
}
#[derive(Debug)]
pub struct WalkingWay {
    line: Polyline,
    turns: Vec<Turn>,
    reached: bool,
    streets: usize,
    nearest_path: bool,
    _allocation: crate::network::OwnedAllocation,
}
impl WalkingWay {
    pub fn line(&self) -> &Polyline {
        &self.line
    }
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }
    pub fn reached(&self) -> bool {
        self.reached
    }
    pub fn streets(&self) -> usize {
        self.streets
    }
    pub fn nearest_path(&self) -> bool {
        self.nearest_path
    }
}
#[derive(Debug)]
pub enum WalkingStep {
    Yield,
    Complete(Option<WalkingWay>),
}
#[derive(Clone, Debug)]
struct Leg {
    edge: Arc<WalkEdge>,
    from: f64,
    to: f64,
}
#[derive(Debug)]
struct Node {
    cost: f64,
    parent: Option<Arc<str>>,
    leg: Leg,
}
#[derive(Debug)]
struct State {
    start: Arc<WalkEdge>,
    end_spot: Option<(Arc<WalkEdge>, Projection)>,
    target: Point,
    nodes: HashMap<Arc<str>, Node>,
    heap: Heap,
    end: Option<Arc<str>>,
    remaining: f64,
    best_cost: f64,
    finish: Option<Leg>,
    iterations: usize,
    skip_check: bool,
}
impl State {
    fn relax(
        &mut self,
        node: &str,
        parent: Option<Arc<str>>,
        leg: Leg,
        cost: f64,
        scratch: &mut Scratch,
    ) -> Result<(), NetworkError> {
        if self.nodes.get(node).is_some_and(|n| cost >= n.cost) {
            return Ok(());
        }
        let key = if let Some((key, _)) = self.nodes.get_key_value(node) {
            key.clone()
        } else {
            scratch.node(self.nodes.len(), node)?
        };
        let p = leg.edge.path().at(leg.to);
        let d = distance(self.target[0] - p.x, self.target[1] - p.y);
        self.nodes.insert(key.clone(), Node { cost, parent, leg });
        self.heap.push(cost + d, key.clone(), scratch)?;
        if self.finish.is_none() && d < self.remaining {
            self.remaining = d;
            self.end = Some(key.clone());
        }
        if let Some((e, b)) = &self.end_spot
            && (node == e.raw().u || node == e.raw().v)
        {
            let s = if node == e.raw().u {
                0.
            } else {
                e.path().length()
            };
            let total = cost + (b.s - s).abs();
            if total < self.best_cost {
                self.best_cost = total;
                self.end = Some(key);
                self.finish = Some(Leg {
                    edge: e.clone(),
                    from: s,
                    to: b.s,
                });
            }
        }
        Ok(())
    }
}
#[derive(Debug)]
enum Phase {
    Initial,
    AfterStart(Arc<WalkEdge>, Projection),
    Loop(Box<State>),
    Finished,
}
#[derive(Debug)]
pub struct WalkingSearch {
    from: WalkSpot,
    goal: WalkSpot,
    limits: SearchLimits,
    phase: Phase,
    scratch: Option<Scratch>,
}
struct Parts {
    line: Polyline,
    turns: Vec<Turn>,
    reached: bool,
    streets: usize,
    nearest_path: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WalkConnector {
    Start,
    Destination,
}

impl WalkingSearch {
    /// Same resumable Source search; only actual allocation obligations are
    /// admitted. The caller prepays each returned nearby reference Vec.
    pub fn new_actual(budget:&GraphBudget,from:WalkSpot,goal:WalkSpot,limits:SearchLimits)->Result<Self,NetworkError>{
        let mut search=Self::new(from,goal,limits)?;
        search.scratch=Some(Scratch::new_actual(budget,limits)?);
        Ok(search)
    }
    pub fn new(from: WalkSpot, goal: WalkSpot, limits: SearchLimits) -> Result<Self, NetworkError> {
        finite_point([from.x, from.y])?;
        finite_point([goal.x, goal.y])?;
        Ok(Self {
            from,
            goal,
            limits,
            phase: Phase::Initial,
            scratch: None,
        })
    }
    pub fn resume(
        &mut self,
        g: &WalkGraph,
        near: &mut impl FnMut(Point, f64) -> Vec<Arc<WalkEdge>>,
        access: &mut impl FnMut(Point, Point, i32) -> bool,
        clock_ms: &mut impl FnMut() -> f64,
    ) -> Result<WalkingStep, NetworkError> {
        self.resume_with_connectors(g, near, &mut |_, a, b, level| access(a, b, level), clock_ms)
    }

    /// The start projection must be accessible. The final off-network leg
    /// may instead end at the nearest path (walkingDirections.ts follow).
    pub fn resume_with_connectors(
        &mut self,
        g: &WalkGraph,
        near: &mut impl FnMut(Point, f64) -> Vec<Arc<WalkEdge>>,
        access: &mut impl FnMut(WalkConnector, Point, Point, i32) -> bool,
        clock_ms: &mut impl FnMut() -> f64,
    ) -> Result<WalkingStep, NetworkError> {
        if matches!(self.phase, Phase::Finished) {
            return Err(NetworkError::Invalid("finished walking search"));
        }
        if self.scratch.as_ref().is_some_and(|s|s.actual.is_some()&&!s.allocation.budget().same_owner(g.budget())){
            return Err(NetworkError::Invalid("foreign walking allocation budget"));
        }
        let mut scratch = if let Some(s) = self.scratch.take() {
            s
        } else {
            Scratch::new(g.budget(), self.limits)?
        };
        let mut phase = std::mem::replace(&mut self.phase, Phase::Finished);
        let mut began = None;
        let mut read_clock = || {
            let t = clock_ms();
            if t.is_finite() {
                Ok(t)
            } else {
                Err(NetworkError::Invalid("walking clock"))
            }
        };
        let result = (|| -> Result<Result<Option<Parts>, Phase>, NetworkError> {
            loop {
                match phase {
                    Phase::Initial => {
                        began = Some(read_clock()?);
                        let candidates = near([self.from.x, self.from.y], 30.);
                        if candidates.len() > g.budget().limits().candidates {
                            return Err(NetworkError::Limit("walking start candidates"));
                        }
                        scratch.add(
                            candidates
                                .len()
                                .checked_mul(32)
                                .ok_or(NetworkError::Limit("walking candidates"))?,
                        )?;
                        let Some((a, hit)) = g.nearest(
                            &candidates,
                            [self.from.x, self.from.y],
                            self.from.level,
                            30.,
                            |a, b, level| access(WalkConnector::Start, a, b, level),
                        )?
                        else {
                            return Ok(Ok(None));
                        };
                        if read_clock()? - began.unwrap() > 1.5 {
                            return Ok(Err(Phase::AfterStart(a, hit)));
                        }
                        phase = Phase::AfterStart(a, hit);
                    }
                    Phase::AfterStart(a, hit) => {
                        if !g.owns_edge(&a) {
                            return Err(NetworkError::Invalid("foreign resumed graph"));
                        }
                        if began.is_none() {
                            began = Some(read_clock()?);
                        }
                        let candidates = near([self.goal.x, self.goal.y], 20.);
                        if candidates.len() > g.budget().limits().candidates {
                            return Err(NetworkError::Limit("walking goal candidates"));
                        }
                        scratch.add(
                            candidates
                                .len()
                                .checked_mul(32)
                                .ok_or(NetworkError::Limit("walking candidates"))?,
                        )?;
                        let b = g.nearest(
                            &candidates,
                            [self.goal.x, self.goal.y],
                            self.goal.level,
                            20.,
                            |_, _, _| true,
                        )?;
                        if let Some((e, p)) = &b
                            && Arc::ptr_eq(e, &a)
                        {
                            return Ok(Ok(follow(
                                &[Leg {
                                    edge: a,
                                    from: hit.s,
                                    to: p.s,
                                }],
                                Some(self.goal),
                                &mut |a, b, level| access(WalkConnector::Destination, a, b, level),
                                self.limits,
                                &mut scratch,
                            )?));
                        }
                        let target = b.as_ref().map_or([self.goal.x, self.goal.y], |(e, p)| {
                            let q = e.path().at(p.s);
                            [q.x, q.y]
                        });
                        let mut state = State {
                            start: a.clone(),
                            end_spot: b,
                            target,
                            nodes: HashMap::new(),
                            heap: Heap::default(),
                            end: None,
                            remaining: f64::INFINITY,
                            best_cost: f64::INFINITY,
                            finish: None,
                            iterations: 0,
                            skip_check: false,
                        };
                        state.relax(
                            &a.raw().u,
                            None,
                            Leg {
                                edge: a.clone(),
                                from: hit.s,
                                to: 0.,
                            },
                            hit.s,
                            &mut scratch,
                        )?;
                        state.relax(
                            &a.raw().v,
                            None,
                            Leg {
                                edge: a.clone(),
                                from: hit.s,
                                to: a.path().length(),
                            },
                            a.path().length() - hit.s,
                            &mut scratch,
                        )?;
                        if scratch.actual.is_some(){scratch.stage(std::mem::size_of::<State>())?;}
                        phase = Phase::Loop(Box::new(state));
                    }
                    Phase::Loop(mut state) => {
                        if !g.owns_edge(&state.start) {
                            return Err(NetworkError::Invalid("foreign resumed graph"));
                        }
                        if began.is_none() {
                            began = Some(read_clock()?);
                        }
                        while !state.heap.is_empty() && state.iterations < 7000 {
                            if !state.skip_check
                                && (state.iterations & 31) == 31
                                && read_clock()? - began.unwrap() > 1.5
                            {
                                state.skip_check = true;
                                return Ok(Err(Phase::Loop(state)));
                            }
                            state.skip_check = false;
                            let (score, node) = state.heap.pop().unwrap();
                            state.iterations += 1;
                            if score >= state.best_cost {
                                break;
                            }
                            let entry = state.nodes.get(node.as_ref()).unwrap();
                            let cost = entry.cost;
                            let leg = entry.leg.clone();
                            let p = leg.edge.path().at(leg.to);
                            if score
                                > cost
                                    + distance(state.target[0] - p.x, state.target[1] - p.y)
                                    + 1e-5
                            {
                                continue;
                            }
                            let adj = g.adjacent(node.as_ref());
                            if adj.len() > g.budget().limits().candidates {
                                return Err(NetworkError::Limit("walking adjacency"));
                            }
                            for (e, fwd) in adj {
                                let next = if *fwd { &e.raw().v } else { &e.raw().u };
                                let length = e.path().length();
                                let next_cost =
                                    cost + length * if e.side() > 0. { 1.08 } else { 1. };
                                if state
                                    .nodes
                                    .get(next.as_str())
                                    .is_some_and(|n| next_cost >= n.cost)
                                {
                                    continue;
                                }
                                state.relax(
                                    next,
                                    Some(node.clone()),
                                    Leg {
                                        edge: e.clone(),
                                        from: if *fwd { 0. } else { length },
                                        to: if *fwd { length } else { 0. },
                                    },
                                    next_cost,
                                    &mut scratch,
                                )?;
                            }
                        }
                        if state.end.is_none()
                            || (state.finish.is_none()
                                && state.remaining + 2.
                                    >= distance(
                                        state.target[0] - self.from.x,
                                        state.target[1] - self.from.y,
                                    ))
                        {
                            return Ok(Ok(None));
                        }
                        let mut legs = vec![];
                        let mut node = state.end.clone();
                        while let Some(n) = node {
                            if legs.len() > self.limits.route_plan {
                                return Err(NetworkError::Limit("walking chain"));
                            }
                            let step = state
                                .nodes
                                .get(n.as_ref())
                                .ok_or(NetworkError::Invalid("walking predecessor"))?;
                            if scratch.actual.is_some(){scratch.stage(4*std::mem::size_of::<Leg>())?;}
                            legs.push(step.leg.clone());
                            node = step.parent.clone();
                        }
                        legs.reverse();
                        let reached = state.finish.is_some();
                        if let Some(finish) = state.finish.take() {
                            if scratch.actual.is_some(){scratch.stage(4*std::mem::size_of::<Leg>())?;}
                            legs.push(finish);
                        }
                        return Ok(Ok(follow(
                            &legs,
                            if reached { Some(self.goal) } else { None },
                            &mut |a, b, level| access(WalkConnector::Destination, a, b, level),
                            self.limits,
                            &mut scratch,
                        )?));
                    }
                    Phase::Finished => {
                        return Err(NetworkError::Invalid("finished walking search"));
                    }
                }
            }
        })();
        match result {
            Ok(Err(phase)) => {
                self.phase = phase;
                self.scratch = Some(scratch);
                Ok(WalkingStep::Yield)
            }
            Ok(Ok(Some(parts))) => {
                if scratch.actual.is_some(){
                    let bytes=std::mem::size_of::<WalkingWay>()+parts.line.retained_bytes()
                        +parts.turns.capacity()*std::mem::size_of::<Turn>()
                        +parts.turns.iter().map(|t|t.onto.as_ref().map_or(0,String::capacity)).sum::<usize>();
                    scratch.validate_output(&parts.line,&parts.turns,0,bytes)?;
                }
                let allocation = scratch.finish(&parts.line, &parts.turns, 0)?;
                Ok(WalkingStep::Complete(Some(WalkingWay {
                    line: parts.line,
                    turns: parts.turns,
                    reached: parts.reached,
                    streets: parts.streets,
                    nearest_path: parts.nearest_path,
                    _allocation: allocation,
                })))
            }
            Ok(Ok(None)) => Ok(WalkingStep::Complete(None)),
            Err(error) => Err(error),
        }
    }
}
fn follow(
    legs: &[Leg],
    goal: Option<WalkSpot>,
    access: &mut impl FnMut(Point, Point, i32) -> bool,
    limits: SearchLimits,
    scratch: &mut Scratch,
) -> Result<Option<Parts>, NetworkError> {
    let mut pts: Vec<Point> = vec![];
    let mut turns = vec![];
    let mut distance_so_far = 0.;
    let mut previous: Option<&WalkEdge> = None;
    let mut incoming = None;
    let mut name_bytes = 0_usize;
    for leg in legs {
        if (leg.to - leg.from).abs() < 0.02 {
            continue;
        }
        let e = &leg.edge;
        if scratch.actual.is_some(){
            let lo=leg.from.min(leg.to);let hi=leg.from.max(leg.to);
            let count=2+e.path().cum().iter().filter(|&&s|s>lo&&s<hi).count();
            scratch.slice(count)?;
        }
        let points = slice_path(e.path(), leg.from, leg.to);
        let a = points[0];
        let b = points[1];
        let out = (b[1] - a[1]).atan2(b[0] - a[0]);
        let angle = incoming.map_or(0., |h| turn_of(h, out));
        let kind = if e.raw().hw == "steps" && previous.is_none_or(|p| p.raw().hw != "steps") {
            Some(TurnKind::Stairs)
        } else if angle.abs() > 2.65 {
            Some(TurnKind::Back)
        } else if angle.abs() > 0.82 {
            Some(if angle > 0. {
                TurnKind::Left
            } else {
                TurnKind::Right
            })
        } else {
            None
        };
        if let Some(kind) = kind {
            let onto = e.raw().name.as_ref().filter(|n| {
                !n.is_empty() && previous.and_then(|p| p.raw().name.as_ref()) != Some(*n)
            });
            name_bytes = name_bytes
                .checked_add(onto.map_or(0, |n| n.len()))
                .filter(|n| *n <= limits.bytes)
                .ok_or(NetworkError::Limit("walking turn text"))?;
            if scratch.actual.is_some(){scratch.stage(4*std::mem::size_of::<Turn>()+2*onto.map_or(0,String::len))?;}
            turns.push(Turn {
                at: distance_so_far,
                kind,
                onto: onto.cloned(),
            });
        }
        for p in points {
            let d = pts
                .last()
                .map_or(0., |last| distance(p[0] - last[0], p[1] - last[1]));
            if !pts.is_empty() && d < 0.02 {
                continue;
            }
            distance_so_far += d;
            owned_point(&mut pts, p, limits.line_points,scratch)?;
        }
        if pts.len() > 1 {
            let last = pts[pts.len() - 1];
            let before = pts[pts.len() - 2];
            incoming = Some((last[1] - before[1]).atan2(last[0] - before[0]));
        }
        previous = Some(e);
    }
    let mut nearest_path = false;
    if let Some(goal) = goal
        && let Some(leg) = legs.last()
    {
        let q = leg.edge.path().at(leg.to);
        let last = pts.last().copied().unwrap_or([q.x, q.y]);
        let pin = [goal.x, goal.y];
        if pts.is_empty() {
            owned_point(&mut pts, last, limits.line_points,scratch)?;
        }
        if distance(last[0] - pin[0], last[1] - pin[1]) > 0.25 {
            let level = leg.edge.raw().level.unwrap_or(if leg.edge.raw().bridge {
                1
            } else if leg.edge.raw().tunnel {
                -1
            } else {
                0
            });
            if access(last, pin, level) {
                owned_point(&mut pts, pin, limits.line_points,scratch)?;
            } else {
                nearest_path = true;
            }
        }
    }
    if pts.len() == 1 && nearest_path {
        let p = pts[0];
        owned_point(&mut pts, p, limits.line_points,scratch)?;
    }
    if pts.len() > 1 {
        Ok(Some(Parts {
            line: Polyline::new(pts)?,
            turns,
            reached: goal.is_some(),
            streets: legs.len(),
            nearest_path,
        }))
    } else {
        Ok(None)
    }
}
fn owned_point(pts:&mut Vec<Point>,point:Point,max:usize,scratch:&mut Scratch)->Result<(),NetworkError>{
    if scratch.actual.is_some(){scratch.output(pts.len()+1)?;}
    push_point(pts,point,max)
}

#[cfg(test)]
mod walking_candidates {
    use super::*;

    fn edge(id: &str, a: Point, b: Point) -> RawStreetEdge {
        serde_json::from_value(serde_json::json!({
            "id": id, "u": format!("{id}-a"), "v": format!("{id}-b"),
            "hw": "footway", "width": 2, "pts": [a, b]
        })).unwrap()
    }

    #[test]
    fn andel_inaccessible_east_falls_back_to_west_in_either_order() {
        // First segments of the R1195A original and t164 queries. Only test
        // selection here. The native stencil tests exercise the shoulder.
        let door = [-4475.224202684726, 1274.585539608232];
        let west = [-4496.956601047202, 1270.4587135792167];
        let end = [-4491.9, 1243.83];
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(vec![
            edge("east", [-4476.066659576017, 1278.964362324792], [-4470.07, 1246.51]),
            edge("west", west, end),
        ]).unwrap();
        let edges = graph.edges();
        for order in [[0, 0, 1], [1, 0, 0]] {
            let from = WalkSpot { x: door[0], y: door[1], level: Some(0) };
            let goal = WalkSpot { x: end[0], y: end[1] - 1., level: None };
            let mut search = WalkingSearch::new(from, goal, SearchLimits::default()).unwrap();
            let mut probes = Vec::new();
            let mut radii = Vec::new();
            let result = search.resume_with_connectors(&graph, &mut |_, r| {
                radii.push(r);
                order.iter().map(|&i| edges[i].clone()).collect()
            }, &mut |kind, a, b, level| {
                assert_eq!(level, 0);
                if kind == WalkConnector::Destination {
                    assert_eq!(b, [goal.x, goal.y]);
                    return false;
                }
                assert_eq!(a, door);
                let gap = distance(b[0] - a[0], b[1] - a[1]);
                let east = gap < 1.;
                if east {
                    assert!((gap - 0.03281727044781255).abs() < 1e-8);
                } else {
                    assert!((gap - 22.120755675588697).abs() < 1e-8);
                }
                probes.push(usize::from(!east));
                !east
            }, &mut || 0.).unwrap();
            assert_eq!(radii, [30., 20.]);
            assert_eq!(probes, [order[0], 1 - order[0]]);
            let WalkingStep::Complete(Some(way)) = result else { panic!("expected west") };
            assert_eq!(way.line().pts()[0], west);
            assert!(way.reached() && way.nearest_path());
        }
    }

    #[test]
    fn warmwest_reprojection_keeps_the_shared_suffix_and_only_remaining_turns() {
        // R1198A warmwest-1797651491056 trial/routes.jsonl, t652 and t2036.
        // Reconstruct the recorded points and turn joins. Alternate edge
        // direction to exercise reverse slicing, not to infer map ownership.
        let points = [
            [-4500.58, 1289.54], [-4491.9, 1243.83], [-4483.15, 1184.3],
            [-4480.85, 1184.66], [-4475.55, 1185.53], [-4470.47, 1186.37],
            [-4468.57, 1186.66], [-4467.69, 1182.53], [-4466.78, 1181.93],
            [-4465.77, 1181.72], [-4465.55, 1180.37], [-4464.59, 1174.55],
            [-4463.89, 1170.36], [-4463.62, 1168.66], [-4397.580527153479, 1181.3575865157518],
        ];
        let joins = [0, 1, 2, 3, 4, 6, 9, 10, 11, 13, 14];
        let edges = joins.windows(2).enumerate().map(|(i, pair)| {
            let (a, b) = (pair[0], pair[1]);
            let mut segment = edge(&format!("west-{i}"), points[a], points[b]);
            segment.pts = points[a..=b].to_vec();
            segment.u = a.to_string();
            segment.v = b.to_string();
            if i % 2 == 1 {
                segment.pts.reverse();
                std::mem::swap(&mut segment.u, &mut segment.v);
            }
            segment
        }).collect();
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(edges).unwrap();
        let pin = WalkSpot { x: -4398.8, y: 1187.7, level: None };
        let route = |x, y| {
            let from = WalkSpot { x, y, level: Some(0) };
            let mut search = WalkingSearch::new(from, pin, SearchLimits::default()).unwrap();
            let WalkingStep::Complete(Some(way)) = search.resume(&graph,
                &mut |_, _| graph.edges().to_vec(), &mut |_, _, _| true, &mut || 0.).unwrap()
                else { panic!("expected recorded walking line") };
            way
        };
        let earlier = route(-4492.525447823862, 1247.2573804728859);
        let later = route(-4465.70093164032, 1180.9110177930718);
        assert_eq!((earlier.streets(), later.streets()), (10, 4));
        for (way, start, suffix, length) in [
            (&earlier, [-4492.54995130525, 1247.2527274381353], 1, 171.71125519583137),
            (&later, [-4465.639789607106, 1180.920981679966], 10, 86.13395108654663),
        ] {
            let line = way.line();
            assert!(distance(line.pts()[0][0] - start[0], line.pts()[0][1] - start[1]) < 1e-8);
            assert_eq!(&line.pts()[1..line.pts().len() - 1], &points[suffix..]);
            assert_eq!(line.pts().last(), Some(&[pin.x, pin.y]));
            assert!(line.cum().windows(2).all(|s| s[1] - s[0] >= 0.02));
            assert!((line.length() - length).abs() < 1e-8);
        }
        let left = TurnKind::Left;
        let right = TurnKind::Right;
        assert_eq!(earlier.turns().iter().map(|t| t.kind).collect::<Vec<_>>(), [left, right, right, left]);
        assert_eq!(later.turns().len(), 1);
        let turn = &later.turns()[0];
        assert_eq!(turn.kind, left);
        assert!((turn.at - 12.426271635261552).abs() < 1e-8);
        let trimmed = earlier.line().length() - later.line().length();
        assert!((earlier.turns()[3].at - trimmed - turn.at).abs() < 1e-8);
    }

    fn reversed_stair_edges(exit: &str) -> Vec<RawStreetEdge> {
        // Synthetic chain in walking order. Store every edge backwards so
        // both partial end legs and the bends inside the steps are reversed.
        let legs: [(&str, &str, &[Point]); 7] = [
            ("footway", "Úvoz", &[[0., 0.], [8., 0.], [8., 4.]]),
            ("steps", "Zámecké schody", &[[8., 4.], [9., 1.], [12., 1.]]),
            ("steps", "Zámecké schody", &[[12., 1.], [9., 2.], [9., 7.]]),
            ("steps", "", &[[9., 7.], [15., 7.]]),
            ("footway", "Úvoz", &[[15., 7.], [15., 12.]]),
            ("steps", "Úvoz", &[[15., 12.], [9., 12.]]),
            ("footway", exit, &[[9., 12.], [9., 18.]]),
        ];
        legs.into_iter().enumerate().map(|(i, (hw, name, pts))| {
            let mut raw = edge(&format!("leg-{i}"), pts[1], pts[0]);
            raw.u = (i + 1).to_string();
            raw.v = i.to_string();
            raw.hw = hw.into();
            raw.name = Some(name.into());
            raw.pts = pts.iter().rev().copied().collect();
            raw
        }).collect()
    }

    #[test]
    fn reversed_walk_announces_stairs_only_on_entry_and_uses_sliced_distances() {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(reversed_stair_edges("Nerudova")).unwrap();
        let from = WalkSpot { x: 2., y: -1., level: Some(0) };
        let goal = WalkSpot { x: 8., y: 16., level: None };
        let mut search = WalkingSearch::new(from, goal, SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&graph,
            &mut |_, _| graph.edges().to_vec(), &mut |_, _, _| true, &mut || 0.).unwrap()
            else { panic!("expected the reverse walk") };
        assert!(way.reached() && !way.nearest_path());
        assert_eq!(way.streets(), 7);
        assert_eq!(way.line().pts().first(), Some(&[2., 0.]));
        assert!(way.line().pts().ends_with(&[[9., 16.], [8., 16.]]));
        assert!((way.line().length() - 46.324555320336756).abs() < 1e-8);

        // ce295e034 walkingDirections.ts follow: stairs overrides a back
        // turn on entry and a left on re-entry. Inside the flight normal
        // turns still apply. Repeated and empty names both produce null.
        let expected = [
            (10., TurnKind::Stairs, Some("Zámecké schody")),
            (16.162277660168378, TurnKind::Back, None),
            (24.324555320336756, TurnKind::Right, None),
            (30.324555320336756, TurnKind::Left, Some("Úvoz")),
            (35.324555320336756, TurnKind::Stairs, None),
            (41.324555320336756, TurnKind::Right, Some("Nerudova")),
        ];
        assert_eq!(way.turns().len(), expected.len());
        for (turn, (at, kind, onto)) in way.turns().iter().zip(expected) {
            assert_eq!((turn.kind, turn.onto.as_deref()), (kind, onto));
            assert!((turn.at - at).abs() < 1e-8);
        }
    }

    #[test]
    fn walking_turn_text_charges_only_emitted_utf8_and_releases_refused_output() {
        // SearchLimits.bytes also caps node and candidate work. Keep the
        // final label large enough to isolate the text check on turn six.
        let exit = "Říční".repeat(400);
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(reversed_stair_edges(&exit)).unwrap();
        let from = WalkSpot { x: 2., y: -1., level: Some(0) };
        let goal = WalkSpot { x: 8., y: 16., level: None };
        let usage = || {
            let b = graph.budget().usage();
            (b.bytes, b.points, b.edges, b.references)
        };
        let base = usage();
        // ce295e034 follow emits 16 + 5 + 3600 bytes. The cap itself
        // belongs to Rust. The two repeated names and empty name add zero.
        let names = [Some("Zámecké schody"), None, None, Some("Úvoz"), None, Some(exit.as_str())];
        let exact = 3621;
        for bytes in [exact - 1, exact] {
            let limits = SearchLimits { bytes, ..SearchLimits::default() };
            let mut search = WalkingSearch::new_actual(graph.budget(), from, goal, limits).unwrap();
            let mut time = 0.;
            let mut near = |_: Point, _: f64| graph.edges().to_vec();
            assert!(matches!(search.resume(&graph, &mut near, &mut |_, _, _| true,
                &mut || { time += 2.; time }).unwrap(), WalkingStep::Yield));
            assert!(usage().0 > base.0);
            let result = search.resume(&graph, &mut near, &mut |_, _, _| true, &mut || 0.);
            if bytes < exact {
                assert!(matches!(result, Err(NetworkError::Limit("walking turn text"))));
                // No output or scratch may remain, even before search drops.
                assert_eq!(usage(), base);
                continue;
            }
            let WalkingStep::Complete(Some(way)) = result.unwrap() else {
                panic!("expected a complete independent retry")
            };
            assert!(way.reached() && !way.nearest_path());
            assert_eq!(way.turns().iter().map(|t| t.onto.as_deref()).collect::<Vec<_>>(), names);
            let emitted = way.turns().iter().filter_map(|t| t.onto.as_deref()).map(str::len).sum::<usize>();
            assert_eq!(emitted, exact);
            let retained = output_bytes(way.line(), way.turns(), 0).unwrap();
            assert_eq!(usage(), (base.0 + retained, base.1 + way.line().pts().len(), base.2, base.3));
            drop(way);
            assert_eq!(usage(), base);
        }
    }


    #[test]
    fn walking_slices_pause_before_pop_without_repeating_connectors() {
        use std::cell::Cell;

        // A straight chain keeps the next heap node equal to the number
        // already popped. Source walkingSearch checks before pops 32 and 64.
        let mut graph = WalkGraph::default();
        let chain = (0..70).map(|i| {
            let x = f64::from(i);
            let mut segment = edge(&format!("segment-{i}"), [x, 0.], [x + 1., 0.]);
            segment.u = i.to_string();
            segment.v = (i + 1).to_string();
            segment
        }).collect();
        let _batch = graph.add_batch(chain).unwrap();
        let baseline = graph.budget().usage().bytes;
        let from = WalkSpot { x: 0., y: 1., level: Some(0) };
        let goal = WalkSpot { x: 70., y: 2., level: None };

        // Each slice supplies only its permitted clock reads. None means
        // completion, Some(0) is the yield between start and goal selection.
        let run = |slices: &[(&[f64], Option<usize>)]| {
            let mut search = WalkingSearch::new(from, goal, SearchLimits::default()).unwrap();
            let calls = Cell::new(0);
            for &(times, pause) in slices {
                let mut times = times.iter().copied();
                let result = search.resume_with_connectors(&graph,
                    &mut |point, radius| {
                        let edge = match calls.get() {
                            0 => { assert_eq!((point, radius), ([0., 1.], 30.)); 0 }
                            2 => { assert_eq!((point, radius), ([70., 2.], 20.)); 69 }
                            _ => panic!("unexpected candidate lookup"),
                        };
                        calls.set(calls.get() + 1);
                        vec![graph.edges()[edge].clone()]
                    },
                    &mut |kind, a, b, level| {
                        let expected = match calls.get() {
                            1 => (WalkConnector::Start, [0., 1.], [0., 0.], 0),
                            3 => (WalkConnector::Destination, [70., 0.], [70., 2.], 0),
                            _ => panic!("unexpected connector check"),
                        };
                        assert_eq!((kind, a, b, level), expected);
                        calls.set(calls.get() + 1);
                        true
                    },
                    &mut || times.next().expect("unexpected clock read"),
                ).unwrap();
                assert_eq!(times.next(), None);
                if let Some(popped) = pause {
                    assert!(matches!(result, WalkingStep::Yield));
                    assert!(graph.budget().usage().bytes > baseline);
                    if popped == 0 {
                        assert!(matches!(&search.phase, Phase::AfterStart(..)));
                        assert_eq!(calls.get(), 2);
                    } else {
                        let Phase::Loop(state) = &search.phase else { panic!("expected heap pause") };
                        assert_eq!(calls.get(), 3);
                        assert_eq!(state.iterations, popped);
                        assert_eq!(state.heap.a[0].1.as_ref(), popped.to_string());
                    }
                } else {
                    let WalkingStep::Complete(Some(way)) = result else { panic!("expected route") };
                    assert_eq!(calls.get(), 4);
                    assert!(way.reached() && !way.nearest_path() && way.turns().is_empty());
                    assert_eq!((way.streets(), way.line().length()), (70, 72.));
                    let points = way.line().pts();
                    assert_eq!(points.len(), 72);
                    for (i, &p) in points[..71].iter().enumerate() {
                        assert_eq!(p, [i as f64, 0.]);
                    }
                    assert_eq!(points[71], [70., 2.]);
                }
            }
            assert!(matches!(search.phase, Phase::Finished));
            assert_eq!(graph.budget().usage().bytes, baseline);
        };
        run(&[(&[0., 1.5, 1.5, 1.5], None)]);
        run(&[(&[0., 1.5, 1.5, 1.500001], Some(63)), (&[10.], None)]);
        run(&[
            (&[0., 1.500001], Some(0)),
            (&[10., 11.500001], Some(31)),
            (&[20., 21.500001], Some(63)),
            (&[30.], None),
        ]);
    }

    #[test]
    fn short_legs_and_blocked_pin_use_independent_source_boundaries() {
        // The start uses the walker's actual level. The final connector uses
        // the edge's explicit level, or just the bridge/tunnel sign.
        for (start_level, end_level, explicit) in [(2, 1, None), (-2, -1, None), (3, 3, Some(3))] {
            let mut deck = edge("deck", [0., 0.], [1., 0.]);
            deck.bridge = start_level > 0;
            deck.tunnel = start_level < 0;
            deck.level = explicit;
            let mut graph = WalkGraph::default();
            let _batch = graph.add_batch(vec![deck]).unwrap();
            // The unit segment keeps the station at exactly 0.02 in both directions.
            for length in [0., 0.019999, 0.02] {
                for (a, b) in [(0., length), (length, 0.)] {
                    for gap in [0.25, 0.250001] {
                        let from = WalkSpot { x: a, y: 0., level: Some(start_level) };
                        let goal = WalkSpot { x: b, y: gap, level: None };
                        let mut search = WalkingSearch::new(from, goal, SearchLimits::default()).unwrap();
                        let mut probes = Vec::new();
                        let result = search.resume_with_connectors(&graph,
                            &mut |_, _| graph.edges().to_vec(),
                            &mut |kind, p, q, level| {
                                probes.push((kind, p, q, level));
                                kind == WalkConnector::Start
                            }, &mut || 0.).unwrap();
                        let mut expected = vec![(WalkConnector::Start, [a, 0.], [a, 0.], start_level)];
                        if gap > 0.25 {
                            expected.push((WalkConnector::Destination, [b, 0.], [b, gap], end_level));
                        }
                        assert_eq!(probes, expected);
                        if length < 0.02 && gap == 0.25 {
                            assert!(matches!(result, WalkingStep::Complete(None)));
                            continue;
                        }
                        let WalkingStep::Complete(Some(way)) = result else { panic!("expected path") };
                        let first = if length < 0.02 { b } else { a };
                        assert_eq!(way.line().pts(), &[[first, 0.], [b, 0.]]);
                        assert_eq!(way.line().cum(), &[0., (first - b).abs()]);
                        assert!(way.reached() && way.turns().is_empty());
                        assert_eq!(way.nearest_path(), gap > 0.25);
                    }
                }
            }
        }
    }

    #[test]
    fn nearest_preserves_first_accessible_tie_and_strict_radius() {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(vec![
            edge("above", [0., 20.], [10., 20.]),
            edge("below", [0., -20.], [10., -20.]),
            edge("limit", [0., 30.], [10., 30.]),
        ]).unwrap();
        let e = graph.edges();
        for order in [[0, 1], [1, 0]] {
            let candidates = [e[2].clone(), e[order[0]].clone(), e[order[1]].clone()];
            for radius in [20., 30.] {
                let mut calls = Vec::new();
                let hit = graph.nearest(&candidates, [5., 0.], None, radius, |_, b, level| {
                    calls.push((b, level));
                    true
                }).unwrap();
                if radius == 20. {
                    assert!(hit.is_none() && calls.is_empty());
                } else {
                    assert!(Arc::ptr_eq(&hit.unwrap().0, &candidates[1]));
                    assert_eq!(calls, [([5., if order[0] == 0 { 20. } else { -20. }], 0)]);
                }
            }
        }
    }

    #[test]
    fn nearest_uses_level_span_at_projected_station_before_access() {
        let mut span = edge("span", [0., 1.], [10., 1.]);
        span.level = Some(0);
        span.levels = Some(vec![(5., 2)]);
        let mut bridge = edge("bridge", [0., 2.], [10., 2.]);
        bridge.bridge = true;
        let mut tunnel = edge("tunnel", [0., 3.], [10., 3.]);
        tunnel.tunnel = true;
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(vec![span, bridge, tunnel]).unwrap();
        for (x, level, y) in [(4.999, 2, 2.), (5., 2, 1.), (5., 1, 2.), (5., -2, 3.)] {
            let mut calls = Vec::new();
            let hit = graph.nearest(graph.edges(), [x, 0.], Some(level), 30., |_, b, l| {
                calls.push((b[1], l));
                true
            }).unwrap();
            assert!(hit.is_some());
            assert_eq!(calls, [(y, level)]);
        }
    }
}
