use super::*;
use std::collections::VecDeque;
pub type CheckedPick<'a> = dyn FnMut(&Arc<DriveEdge>, &[Arc<DriveEdge>]) -> Result<Option<Arc<DriveEdge>>,NetworkError> + 'a;
type Pick<'a> = dyn FnMut(&DriveEdge, &[Arc<DriveEdge>]) -> Option<Arc<DriveEdge>> + 'a;
pub struct RouteChoice<'a> {
    pub random: &'a mut dyn FnMut() -> f64,
    pub pick: Option<&'a mut Pick<'a>>,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wide_turning_circle_only_changes_a_free_choice_between_legal_exits() {
        use crate::vehicle::traffic_turn_radius;
        let edge = |u: &str, v: &str, pts: [[f64; 2]; 2], hw: &str| {
            serde_json::from_value::<crate::network::RawStreetEdge>(serde_json::json!({
                "id": v, "u": u, "v": v, "hw": hw, "oneway": true,
                "width": 3.75, "lanes": 1, "pts": pts,
            })).unwrap()
        };
        let origin = [0., 0.];
        for side in [-1., 1.] {
            for other in ["blocked", "busway", "tight", "through"] {
                let mut roads = vec![
                    edge("start", "a", [[-14., 0.], origin], "residential"),
                    edge("a", "bend", [origin, [-8., 14. * side]], "residential"),
                ];
                match other {
                    "blocked" => {}
                    "busway" => roads.push(edge("a", "bus", [origin, [30., 0.]], "busway")),
                    "tight" => roads.push(edge("a", "other", [origin, [-8., -14. * side]], "residential")),
                    _ => roads.push(edge("a", "through", [origin, [30., 0.]], "residential")),
                }
                let mut graph = DriveGraph::default();
                let batch = graph.add_batch(roads).unwrap();
                for kind in ["sedan", "van", "pickup"] {
                    let mut draws = 0;
                    let mut route = Route::cruising(
                        &graph, batch.edges()[0].clone(), 0.,
                        &mut || { draws += 1; 0.01 }, traffic_turn_radius(kind),
                    ).unwrap();
                    let expected = if other == "through" && kind != "sedan" { "through" } else { "bend" };
                    assert_eq!(route.legs()[2].edge().unwrap().raw().id, expected);
                    assert_eq!(draws, 1);
                    let mut choice = RouteChoice { random: &mut || panic!("assigned turn"), pick: None };
                    route.follow(&graph, Some(vec![batch.edges()[1].clone()]), &mut choice).unwrap();
                    assert_eq!(route.legs()[2].edge().unwrap().raw().id, "bend");
                }
            }
        }
    }

    #[test]
    fn postovka_extends_the_last_lane_when_the_adjacent_tile_arrives() {
        let road = |a: i32, b: i32, hw: &str| {
            serde_json::from_value::<crate::network::RawStreetEdge>(serde_json::json!({
                "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(),
                "hw":hw, "oneway":true, "lanes":1, "width":3.75, "pts":[[30*a,0],[30*b,0]]
            })).unwrap()
        };
        let mut g = DriveGraph::default();
        let tile = g.add_batch(vec![road(0, 1, "primary")]).unwrap();
        let mut route = Route::new(
            &g, tile.edges()[0].clone(), 30.,
            &mut RouteChoice { random: &mut || panic!("no exits"), pick: None },
            RouteOptions { main: false, lean: true }, SearchLimits::default(),
        ).unwrap();
        assert!(route.awaiting_exit(&g, &mut || panic!("still loading")).unwrap());
        let _reserved = g.add_batch(vec![road(1, 3, "busway")]).unwrap();
        assert!(route.awaiting_exit(&g, &mut || panic!("reserved lane")).unwrap());
        let _exit = g.add_batch(vec![road(1, 2, "primary")]).unwrap();
        let mut draws = 0;
        assert!(!route.awaiting_exit(&g, &mut || { draws += 1; 0. }).unwrap());
        assert_eq!(draws, 1);
        assert!(route.legs()[0].edge().is_none());
        assert!((route.lookahead(0.).p.x - 30.).abs() < 0.01);
        assert!((route.lookahead(5.).p.x - 35.).abs() < 0.01);
        assert_eq!(route.head().raw().id, "1>2");
        assert!(!route.awaiting_exit(&g, &mut || panic!("duplicate draw")).unwrap());
    }

    #[test]
    fn through_road_loaded_after_fallback_turn_has_priority_before_commitment() {
        let edges = |tile: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../../public/data/praha_now/tiles/{tile}.json"));
            let t: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            serde_json::from_value::<Vec<crate::network::RawStreetEdge>>(t["drive"].clone()).unwrap()
        };
        // The middle tile of most Legií contains both directions of the
        // bridge, but neither continuation. Reproduce both approaches.
        for (tile, incoming, outgoing) in [
            ("54_61", "1225419809>299059749>0", "299059749>8810430>0"),
            ("52_61", "299059749>1225419809>0", "1225419809>25674704>0"),
        ] {
            let mut g = DriveGraph::default();
            let bridge = g.add_batch(edges("53_61")).unwrap();
            let start = bridge.edges().iter().find(|e| e.raw().id == incoming).unwrap();
            let make = |g: &DriveGraph, lean| Route::new(
                g, start.clone(), start.path().length() - 24.,
                &mut RouteChoice { random: &mut || 0.25, pick: None },
                RouteOptions { main: false, lean }, SearchLimits::default(),
            ).unwrap();
            let mut route = make(&g, true);
            let mut explicit = make(&g, false);
            let mut turning = make(&g, true);
            let mut planned = make(&g, true);
            let back = route.legs()[2].edge().unwrap().clone();
            assert_eq!(Some(back.serial()), start.twin());
            assert!(!route.awaiting_exit(&g, &mut || panic!("unloaded")).unwrap());
            let mut choice = RouteChoice { random: &mut || 0.25, pick: None };
            planned.follow(&g, Some(vec![back.clone()]), &mut choice).unwrap();
            turning.advance(&g, 18., &mut choice).unwrap();
            assert!(turning.legs()[0].edge().is_none());
            if tile == "54_61" {
                // Both the MPV and its predecessor were observed on this turn.
                for (s, x, y) in [(8.36, -3772.5, 2415.7), (15.82, -3769.8, 2420.9)] {
                    let p = route.legs()[1].path().at(s);
                    assert!((p.x-x).hypot(p.y-y) < 1.5, "recorded approach: {} {}", p.x, p.y);
                }
            }
            let _bank = g.add_batch(edges(tile)).unwrap();
            let before = route.lookahead(0.).p;
            assert!(!route.awaiting_exit(&g, &mut || 0.25).unwrap());
            assert_eq!(route.legs()[2].edge().unwrap().raw().id, outgoing);
            let after = route.lookahead(0.).p;
            assert_eq!([before.x, before.y, before.ang], [after.x, after.y, after.ang]);
            for other in [&mut explicit, &mut planned, &mut turning] {
                assert!(!other.awaiting_exit(&g, &mut || panic!("preserve turn")).unwrap());
                let next = if other.legs()[0].edge().is_some() { 2 } else { 1 };
                assert_eq!(other.legs()[next].edge().unwrap().serial(), back.serial());
            }
            assert!(!route.awaiting_exit(&g, &mut || panic!("already updated")).unwrap());
        }
    }

    #[test]
    fn actual_source_ahead_omits_exact_world_zero_but_retains_tiny_nonzero_pieces() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/routing.json"))
                .unwrap();
        for c in fixture["aheadBoundaries"].as_array().unwrap() {
            let budget = GraphBudget::new(GraphLimits::default());
            let legs = c["legs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| RouteLeg {
                    path: LegPath::Curve(
                        Polyline::new(serde_json::from_value(l["pts"].clone()).unwrap()).unwrap(),
                    ),
                    s0: l["s0"].as_f64().unwrap(),
                    s1: l["s1"].as_f64().unwrap(),
                    turn: None,
                    speed: None,
                })
                .collect();
            let route = Route {
                legs,
                s: c["s"].as_f64().unwrap(),
                dead: false,
                ended: false,
                options: Default::default(),
                turn_radius: 0.,
                plan: None,
                limits: Default::default(),
                _allocation: budget.reserve_owned(65_536, 8192).unwrap(),
                plan_allocation: None,
            };
            let mut out = vec![];
            let pieces = route
                .ahead(
                    c["back"].as_f64().unwrap(),
                    c["fwd"].as_f64().unwrap(),
                    &mut out,
                )
                .unwrap();
            assert_eq!(pieces, c["pieces"].as_u64().unwrap() as usize);
            let expected = c["out"].as_array().unwrap();
            assert_eq!(out.len(), expected.len());
            for (a, b) in out.iter().zip(expected) {
                assert!((a - b.as_f64().unwrap()).abs() < 1e-8);
            }
            for p in out.as_chunks::<5>().0 {
                assert!(
                    p[0] != p[2] || p[1] != p[3],
                    "identical endpoints are not a world-space segment"
                );
            }
            if c["fwd"].as_f64() == Some(1e-12) && c["legs"][0]["pts"][0][0].as_f64() == Some(0.) {
                assert_eq!(pieces, 1);
                assert_eq!(out[2] - out[0], 1e-12);
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct RouteOptions {
    pub main: bool,
    pub lean: bool,
}
#[derive(Debug)]
enum LegPath {
    Lane(Arc<DriveEdge>),
    Curve(Polyline),
}
#[derive(Debug)]
pub struct RouteLeg {
    path: LegPath,
    s0: f64,
    s1: f64,
    turn: Option<f64>,
    speed: Option<f64>,
}
impl RouteLeg {
    pub fn path(&self) -> &Polyline {
        match &self.path {
            LegPath::Lane(e) => e.path(),
            LegPath::Curve(p) => p,
        }
    }
    pub fn edge(&self) -> Option<&Arc<DriveEdge>> {
        match &self.path {
            LegPath::Lane(e) => Some(e),
            _ => None,
        }
    }
    pub fn start(&self) -> f64 {
        self.s0
    }
    pub fn end(&self) -> f64 {
        self.s1
    }
    pub fn turn(&self) -> Option<f64> {
        self.turn
    }
    pub fn speed(&self) -> Option<f64> {
        self.speed
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct RouteLook {
    pub p: PathPoint,
    pub limit: f64,
}
#[derive(Debug)]
pub struct Route {
    legs: VecDeque<RouteLeg>,
    s: f64,
    dead: bool,
    ended: bool,
    options: RouteOptions,
    turn_radius: f64,
    plan: Option<VecDeque<Arc<DriveEdge>>>,
    limits: SearchLimits,
    _allocation: crate::network::OwnedAllocation,
    plan_allocation: Option<crate::network::OwnedAllocation>,
}
impl Route {
    // Speeds in m/s before each driver's cruise adjustment. Rail
    // crossings also use these when estimating when the tail clears.
    pub(crate) const TIGHT_TURN: f64 = 4.5;
    pub(crate) const MIN_TURN: f64 = 2.4;

    pub fn new(
        g: &DriveGraph,
        edge: Arc<DriveEdge>,
        s: f64,
        choice: &mut RouteChoice<'_>,
        options: RouteOptions,
        limits: SearchLimits,
    ) -> Result<Self, NetworkError> {
        Self::new_checked(g, edge, s, choice, options, limits, &mut None, 0.)
    }
    pub(crate) fn cruising(
        g: &DriveGraph, edge: Arc<DriveEdge>, s: f64, random: &mut dyn FnMut() -> f64,
        turn_radius: f64,
    ) -> Result<Self, NetworkError> {
        Self::new_checked(
            g, edge, s, &mut RouteChoice { random, pick: None },
            RouteOptions { main: false, lean: true }, SearchLimits::default(), &mut None, turn_radius,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_checked_pick(g:&DriveGraph,edge:Arc<DriveEdge>,s:f64,choice:&mut RouteChoice<'_>,options:RouteOptions,limits:SearchLimits,pick:&mut CheckedPick<'_>)->Result<Self,NetworkError>{
        Self::new_checked(g, edge, s, choice, options, limits, &mut Some(pick), 0.)
    }
    #[allow(clippy::too_many_arguments)]
    fn new_checked(
        g: &DriveGraph, edge: Arc<DriveEdge>, s: f64, choice: &mut RouteChoice<'_>,
        options: RouteOptions, limits: SearchLimits, pick: &mut Option<&mut CheckedPick<'_>>,
        turn_radius: f64,
    ) -> Result<Self, NetworkError> {
        if !g.owns_edge(&edge) || !s.is_finite() {
            return Err(NetworkError::Invalid("route start"));
        }
        let allocation = g.budget().reserve_owned(36, 8192)?;
        let length = edge.path().length();
        let mut route = Self {
            legs: VecDeque::from([RouteLeg {
                path: LegPath::Lane(edge),
                s0: 0.,
                s1: length,
                turn: None,
                speed: None,
            }]),
            s,
            dead: false,
            ended: false,
            options,
            turn_radius,
            plan: None,
            limits,
            _allocation: allocation,
            plan_allocation: None,
        };
        route.extend_checked(g, choice,pick)?;
        Ok(route)
    }
    pub fn legs(&self) -> &VecDeque<RouteLeg> {
        &self.legs
    }
    pub fn station(&self) -> f64 {
        self.s
    }
    pub fn dead(&self) -> bool {
        self.dead
    }
    pub fn ended(&self) -> bool {
        self.ended
    }
    pub fn plan(&self) -> Option<&VecDeque<Arc<DriveEdge>>> {
        self.plan.as_ref()
    }
    pub fn head(&self) -> &Arc<DriveEdge> {
        self.legs
            .iter()
            .find_map(RouteLeg::edge)
            .expect("route always retains a lane")
    }
    fn owned_by(&self, g: &DriveGraph) -> Result<(), NetworkError> {
        if g.owns_edge(self.head()) {
            Ok(())
        } else {
            Err(NetworkError::Invalid("foreign route graph"))
        }
    }
    pub fn extend(
        &mut self,
        g: &DriveGraph,
        choice: &mut RouteChoice<'_>,
    ) -> Result<(), NetworkError> {
        self.extend_checked(g,choice,&mut None)
    }
    fn extend_checked(&mut self,g:&DriveGraph,choice:&mut RouteChoice<'_>,checked:&mut Option<&mut CheckedPick<'_>>)->Result<(),NetworkError>{
        self.owned_by(g)?;
        while !self.dead {
            let mut edges=self.legs.iter().rev().filter_map(|l|l.edge());
            let n=edges.clone().count();
            if n>=16 || (n>=4 && !edges.next().is_some_and(|e|e.meets() ||
                (e.path().length()<12. && edges.next().is_some_and(|prev|prev.meets())))) {break;}
            let Some(e) = self.legs.back().and_then(RouteLeg::edge).cloned() else {
                return Ok(());
            };
            if n>=4 {self._allocation.ensure_owned((n+1)*9,(n+1)*2048)?;}
            let next = if let Some(plan) = &mut self.plan {
                plan.pop_front()
            } else {
                let picked = if checked.is_some()||choice.pick.is_some() {
                    let out = g.outgoing(&e.raw().v);
                    if out.len() > g.budget().limits().candidates {
                        return Err(NetworkError::Limit("route pick candidates"));
                    }
                    let _picked = g.budget().reserve_owned(
                        0,
                        out.len()
                            .checked_mul(16)
                            .ok_or(NetworkError::Limit("route pick bytes"))?,
                    )?;
                    let opts: Vec<_> = out
                        .iter()
                        .filter(|f| Some(f.serial()) != e.twin())
                        .cloned()
                        .collect();
                    if let Some(pick)=checked{pick(&e,&opts)?}else{choice.pick.as_mut().unwrap()(&e,&opts)}
                } else {
                    None
                };
                if picked.is_some() {
                    picked
                } else if g.outgoing(&e.raw().v).is_empty() {
                    None
                } else {
                    let previous = self.legs.iter().rev().filter_map(RouteLeg::edge).nth(1);
                    g.next_after(
                        previous.map(Arc::as_ref),
                        &e,
                        (choice.random)(),
                        self.options.main,
                        self.options.lean,
                        self.turn_radius,
                    )?
                }
            };
            let Some(f) = next else {
                if self.plan.is_none() {
                    self.dead = true;
                }
                return Ok(());
            };
            if !g.owns_edge(&f) {
                return Err(NetworkError::Invalid("foreign route plan edge"));
            }
            self.append_turn(e,f)?;
        }
        Ok(())
    }
    fn append_turn(&mut self,e:Arc<DriveEdge>,f:Arc<DriveEdge>)->Result<(),NetworkError>{
        let last = self.legs.back().unwrap();
        let (to, trim) = junction_stations(&e, &f, self.options.main, last.s0);
        let a = e.path().at(to);
        // A short central link can leave the exit lane a road width
        // to the side. Give a through driver space on the long outgoing
        // lane to make that shift, keeping the whole approach intact.
        let mut b = f.path().at(trim);
        let mut trim = trim;
        if self.options.lean && !self.options.main && e.path().length() < 6.
            && turn_of(a.ang, b.ang).abs() < 0.6
        {
            let (s, c) = a.ang.sin_cos();
            let (x, y) = (b.x - a.x, b.y - a.y);
            let across = (y*c - x*s).abs();
            if across > 4. && (x*c + y*s).abs() < 0.5*across {
                trim = trim.max(7_f64.min(f.path().length() / 3.));
                b = f.path().at(trim);
            }
        }
        let turn = turn_of(a.ang, b.ang).abs();
        // Charge actual retained connectors before allocating the new
        // Polyline. The 2 KiB per lane pair covers even the longest bend.
        let mut buffer = [[0.; 2]; JUNCTION_POINTS];
        let samples = junction_samples(a, b, &mut buffer);
        let points = self.legs.iter().filter(|l| l.edge().is_none())
            .map(|l| l.path().pts().len()).sum::<usize>() + samples.len();
        if !self._allocation.covers_owned(points, 0) {
            self._allocation.ensure_owned(points, 0)?;
        }
        let path = Polyline::new(samples.to_vec())?;
        self.legs.back_mut().unwrap().s1 = to;
        self.legs.push_back(RouteLeg {
            path: LegPath::Curve(path),
            s0: 0.,
            s1: 0.,
            turn: Some(turn),
            speed: Some(e.speed().min(f.speed())),
        });
        let last = self.legs.back_mut().unwrap();
        last.s1 = last.path().length();
        let length = f.path().length();
        self.legs.push_back(RouteLeg {
            path: LegPath::Lane(f),
            s0: trim,
            s1: length,
            turn: None,
            speed: None,
        });
        Ok(())
    }
    pub(crate) fn take_path(&mut self,g:&DriveGraph,path:&[Arc<DriveEdge>],random:&mut dyn FnMut()->f64)->Result<(),NetworkError>{
        self.owned_by(g)?;
        if path.len()>self.limits.route_plan || path.iter().any(|e|!g.owns_edge(e)){return Err(NetworkError::Invalid("turn aside path"));}
        self._allocation.ensure_owned((path.len()+1)*9,(path.len()+1)*2048)?;
        let i=self.legs.iter().position(|l|l.edge().is_some()).unwrap();
        self.legs.truncate(i+1);
        self.legs[i].s1=self.head().path().length();
        self.plan=None;
        self.plan_allocation=None;
        self.dead=false;
        for f in path{
            let e=self.legs.back().and_then(RouteLeg::edge).unwrap().clone();
            self.append_turn(e,f.clone())?;
        }
        self.extend(g,&mut RouteChoice{random,pick:None})
    }
    pub fn follow(
        &mut self,
        g: &DriveGraph,
        plan: Option<Vec<Arc<DriveEdge>>>,
        choice: &mut RouteChoice<'_>,
    ) -> Result<(), NetworkError> {
        self.owned_by(g)?;
        let (plan, allocation) = if let Some(mut plan) = plan {
            if plan.len() > self.limits.route_plan || plan.iter().any(|e| !g.owns_edge(e)) {
                return Err(NetworkError::Limit("route plan"));
            }
            plan.shrink_to_fit();
            let bytes = plan
                .capacity()
                .checked_mul(16)
                .ok_or(NetworkError::Limit("route plan bytes"))?;
            (
                Some(VecDeque::from(plan)),
                Some(g.budget().reserve_owned(0, bytes)?),
            )
        } else {
            (None, None)
        };
        let i = self.legs.iter().position(|l| l.edge().is_some()).unwrap();
        self.legs.truncate(i + 1);
        self.legs[i].s1 = self.head().path().length();
        self.plan = plan;
        self.plan_allocation = allocation;
        self.dead = false;
        self.extend(g, choice)
    }
    pub fn to(&self, edge: &Arc<DriveEdge>, s: f64) -> f64 {
        let mut d = 0.;
        let mut from = self.s;
        for (i, l) in self.legs.iter().enumerate() {
            if l.edge().is_some_and(|e| Arc::ptr_eq(e, edge)) && s >= from - 0.5 {
                return d + s - from;
            }
            d += l.s1 - from;
            from = self.legs.get(i + 1).map_or(0., |l| l.s0);
        }
        f64::INFINITY
    }
    pub(crate) fn can_choose_exit(&self) -> bool {
        !self.ended && self.plan.is_none() && self.options.lean && !self.options.main
    }
    // A physical car can reach the last point of a lane before its
    // neighbours were known to navigation. Projection clamps to that
    // point, so waiting for an overshoot will never extend this route.
    // Retry an ordinary driver's choice only once a legal exit exists.
    pub(crate) fn awaiting_exit(
        &mut self,
        g: &DriveGraph,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        if !self.can_choose_exit() {
            return Ok(false);
        }
        let missing = self.dead && self.legs.len() == 1;
        // A two-way road on a tile boundary may have offered only the
        // reverse lane when this route was drawn. Revisit that choice on
        // the incoming lane, never after starting the actual connector.
        let back = if !missing {
            let Some(from) = self.legs[0].edge() else { return Ok(false) };
            let Some(to) = self.legs.get(2).and_then(RouteLeg::edge) else { return Ok(false) };
            if Some(to.serial()) != from.twin() {
                return Ok(false);
            }
            Some(to.serial())
        } else {
            None
        };
        let exits = g.outgoing(&self.head().raw().v);
        if exits.len() > g.budget().limits().candidates {
            return Err(NetworkError::Limit("next edge candidates"));
        }
        if !exits.iter().any(|e| Some(e.serial()) != back && e.allows_ordinary(false)) {
            return Ok(missing);
        }
        let mut choice = RouteChoice { random, pick: None };
        self.follow(g, None, &mut choice)?;
        // A late tile can even arrive inside the trimmed connector.
        // Transfer any excess station, leaving the rigid body untouched.
        self.advance(g, 0., &mut choice)?;
        Ok(false)
    }

    pub fn advance(
        &mut self,
        g: &DriveGraph,
        ds: f64,
        choice: &mut RouteChoice<'_>,
    ) -> Result<PathPoint, NetworkError> {
        self.advance_checked(g,ds,choice,&mut None)
    }
    pub fn advance_with_checked_pick(&mut self,g:&DriveGraph,ds:f64,choice:&mut RouteChoice<'_>,pick:&mut CheckedPick<'_>)->Result<PathPoint,NetworkError>{
        self.advance_checked(g,ds,choice,&mut Some(pick))
    }
    fn advance_checked(&mut self,g:&DriveGraph,ds:f64,choice:&mut RouteChoice<'_>,pick:&mut Option<&mut CheckedPick<'_>>)->Result<PathPoint,NetworkError>{
        self.owned_by(g)?;
        if !ds.is_finite() || !(self.s + ds).is_finite() {
            return Err(NetworkError::Invalid("route distance"));
        }
        self.s += ds;
        let mut transitions = 0;
        while self.s > self.legs[0].s1 {
            if self.legs.len() == 1 {
                self.s = self.legs[0].s1;
                self.ended = true;
                break;
            }
            if transitions >= self.limits.route_transitions {
                return Err(NetworkError::Limit("route transitions"));
            }
            transitions += 1;
            let over = self.s - self.legs[0].s1;
            self.legs.pop_front();
            self.s = self.legs[0].s0 + over;
            self.extend_checked(g, choice,pick)?;
        }
        Ok(self.legs[0].path().at(self.s))
    }
    pub fn lookahead(&self, mut d: f64) -> RouteLook {
        let mut s = self.s;
        let mut limit = f64::INFINITY;
        for (i, l) in self.legs.iter().enumerate() {
            limit = limit
                .min(
                    l.edge()
                        .map_or(l.speed.unwrap_or(f64::INFINITY), |e| e.speed_along(s,s+d)),
                )
                .min(match l.turn {
                    Some(a) if a > std::f64::consts::FRAC_PI_2 && a <= SHARP => {
                        // As a turn starts doubling back, allow time
                        // for the car to change heading. Blend from
                        // the normal limit at 90° to a nominal yaw rate
                        // of 0.75 rad/s at 112.5°.
                        let radius = l.s1 / a;
                        let speed = (0.75 * radius).clamp(Self::MIN_TURN, Self::TIGHT_TURN);
                        let share = ((a - std::f64::consts::FRAC_PI_2) / std::f64::consts::FRAC_PI_8).min(1.);
                        Self::TIGHT_TURN + share * (speed - Self::TIGHT_TURN)
                    }
                    Some(a) if a > 1.1 => Self::TIGHT_TURN,
                    Some(a) if a > 0.5 => 7.,
                    _ => f64::INFINITY,
                });
            if s + d <= l.s1 {
                return RouteLook {
                    p: l.path().at(s + d),
                    limit,
                };
            }
            d -= l.s1 - s;
            s = self.legs.get(i + 1).map_or(l.s1, |l| l.s0);
        }
        let last = self.legs.back().unwrap();
        RouteLook {
            p: last.path().at(last.s1),
            limit,
        }
    }
    pub fn ahead(&self, back: f64, fwd: f64, out: &mut Vec<f64>) -> Result<usize, NetworkError> {
        self.ahead_bounded(back, fwd, out, self.limits.line_points)
    }
    pub(crate) fn ahead_bounded(
        &self,
        back: f64,
        fwd: f64,
        out: &mut Vec<f64>,
        max: usize,
    ) -> Result<usize, NetworkError> {
        self.ahead_bounded_with_growth(back,fwd,out,max,|_,_|Ok(()))
    }
    /// Same single traversal/output order; an owning caller pays any real Vec
    /// growth before resize. The public historical producer remains unchanged.
    pub(crate) fn ahead_bounded_with_growth(
        &self,back:f64,fwd:f64,out:&mut Vec<f64>,max:usize,
        mut grow:impl FnMut(&mut Vec<f64>,usize)->Result<(),NetworkError>,
    )->Result<usize,NetworkError>{
        if !back.is_finite() || !fwd.is_finite() {
            return Err(NetworkError::Invalid("route ahead query"));
        }
        let mut n = 0;
        let mut d = -back.min(self.s);
        for (li, l) in self.legs.iter().enumerate() {
            if d >= fwd {
                break;
            }
            let p = l.path();
            let from = if li == 0 { self.s + d } else { l.s0 };
            let to = l.s1.min(from + fwd - d);
            let mut lo = 1;
            let mut hi = p.cum().len() - 1;
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if p.cum()[mid] <= from {
                    lo = mid + 1
                } else {
                    hi = mid
                }
            }
            for i in lo..p.cum().len() {
                if p.cum()[i - 1] >= to {
                    break;
                }
                let a = p.pts()[i - 1];
                let b = p.pts()[i];
                let len = p.cum()[i] - p.cum()[i - 1];
                if len < 1e-6 {
                    continue;
                }
                let t0 = ((from - p.cum()[i - 1]) / len).max(0.);
                let t1 = ((to - p.cum()[i - 1]) / len).min(1.);
                if t1 <= t0 {
                    continue;
                }
                let ax = a[0] + (b[0] - a[0]) * t0;
                let ay = a[1] + (b[1] - a[1]) * t0;
                let bx = a[0] + (b[0] - a[0]) * t1;
                let by = a[1] + (b[1] - a[1]) * t1;
                // Match source's exact world-space zero-length guard. Tiny
                // nonzero pieces retain their source stations and endpoints.
                if ax == bx && ay == by {
                    continue;
                }
                if n >= self.limits.line_points.min(max) {
                    return Err(NetworkError::Limit("route ahead pieces"));
                }
                let k = n * 5;
                n += 1;
                if out.len() < k + 5 {
                    grow(out,k+5)?;
                    out.resize(k + 5, 0.);
                }
                out[k] = ax;
                out[k + 1] = ay;
                out[k + 2] = bx;
                out[k + 3] = by;
                out[k + 4] = d + p.cum()[i - 1] + t0 * len - from;
            }
            d += (to - from).max(0.);
        }
        Ok(n)
    }
}
