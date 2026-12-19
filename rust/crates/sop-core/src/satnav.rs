//! Source satnav.ts target priority, progress and replan/arrival policy.
//! Plans are genuine existing routing outputs; this owner moves no actor.
use crate::{
    network::{NetworkError, Point, Polyline, project},
    routing::{DriveWay, Driver, Turn, WalkSpot, WalkingWay},
};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Goal {
    point: Point,
    name: String,
}
impl Goal {
    pub fn point(&self) -> Point {
        self.point
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn new(point: Point, name: String) -> Result<Self, NetworkError> {
        if !valid(point) || name.len() > 256 || name.chars().any(char::is_control) {
            return Err(NetworkError::Invalid("navigation goal"));
        }
        Ok(Self { point, name })
    }
}

fn valid(p: Point) -> bool {
    p.into_iter().all(|v| v.is_finite() && v.abs() <= 1e7)
}
#[derive(Clone, Copy, Debug)]
pub struct Target<'a> {
    pub point: Point,
    pub name: &'a str,
    pub job: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Driving(Driver),
    Walking(WalkSpot),
    Other,
}
impl Mode {
    fn walking(self) -> bool {
        matches!(self, Self::Walking(_))
    }
    fn driving(self) -> bool {
        matches!(self, Self::Driving(_))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Contact {
    #[default]
    None,
    Approach,
    /// Actual Source handoff label is eligible now (not already exchanged).
    Exchange,
}
#[derive(Clone, Copy, Debug)]
pub enum Request {
    Drive { from: Driver, goal: Point },
    Walk { from: WalkSpot, goal: Point },
}
#[derive(Debug)]
pub enum Way {
    Drive(DriveWay),
    Walk(WalkingWay),
}
impl Way {
    pub fn line(&self) -> &Polyline {
        match self {
            Self::Drive(w) => w.line(),
            Self::Walk(w) => w.line(),
        }
    }
    pub fn turns(&self) -> &[Turn] {
        match self {
            Self::Drive(w) => w.turns(),
            Self::Walk(w) => w.turns(),
        }
    }
    pub fn reached(&self) -> bool {
        match self {
            Self::Drive(w) => w.reached(),
            Self::Walk(w) => w.reached(),
        }
    }
    pub fn nearest_path(&self) -> bool {
        matches!(self,Self::Walk(w) if w.nearest_path())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrival {
    Picked,
    NearestFootpath,
}
#[derive(Debug, Default)]
pub struct State {
    goal: Option<Goal>,
    job: Option<Point>,
    quiet: bool,
    here: bool,
    way: Option<Way>,
    planned: Option<Point>,
    walking: bool,
    driving: bool,
    station: f64,
    off: f64,
    wait: f64,
    age: f64,
    learnt: usize,
    arrow_offset: f64,
}
impl State {
    pub fn goal(&self) -> Option<&Goal> {
        self.goal.as_ref()
    }
    pub fn target(&self) -> Option<Target<'_>> {
        self.goal
            .as_ref()
            .map(|g| Target {
                point: g.point,
                name: &g.name,
                job: false,
            })
            .or_else(|| {
                self.job.filter(|_| !self.quiet).map(|p| Target {
                    point: p,
                    name: "",
                    job: true,
                })
            })
    }
    pub fn pick(&mut self, goal: Option<Goal>) {
        self.goal = goal;
        if self.goal.is_none() && self.job.is_some() {
            self.quiet = true;
        }
        self.drop_way();
    }
    pub fn way(&self) -> Option<&Way> {
        self.way.as_ref()
    }
    pub fn station(&self) -> f64 {
        self.station
    }
    pub fn walking(&self) -> bool {
        self.walking
    }
    pub fn driving(&self) -> bool {
        self.driving
    }
    pub fn here(&self) -> bool {
        self.here
    }
    pub fn quiet(&self) -> bool {
        self.quiet
    }
    pub fn wait(&self) -> f64 {
        self.wait
    }
    pub fn arrow_offset(&self) -> f64 {
        self.arrow_offset
    }
    pub fn drawn(&self) -> Option<&Way> {
        self.way.as_ref().filter(|_| self.walking || self.driving)
    }
    /// Source satnav.ts signal(): only a driving line shown on the road can
    /// indicate; walking directions and a missing way never do. `speed` is the
    /// Source Car.speed (planar hypot).
    pub fn signal(&self, speed: f64) -> Option<crate::indicators::Side> {
        match self.drawn() {
            Some(Way::Drive(w)) if self.driving => {
                crate::indicators::signal(w.turns(), self.station, speed)
            }
            _ => None,
        }
    }
    /// Also used when genuine graph receipts retire. Retaining Goal is separate
    /// from retaining an invalid plan, as with Source's walking-mode transition.
    pub fn drop_way(&mut self) {
        self.way = None;
        self.planned = None;
        self.station = 0.;
        self.off = 0.;
        self.wait = 0.;
    }
    /// Source calls this with its existing frame dt. Native supplies actual
    /// fixed-step dt; map/pause/Metro holds pass no advancing simulation step.
    #[allow(clippy::too_many_arguments)]
    pub fn update<E: From<NetworkError>>(
        &mut self,
        dt: f64,
        mode: Mode,
        me: Point,
        job: Option<Point>,
        contact: Contact,
        learnt: usize,
        plan: &mut impl FnMut(Request) -> Result<Option<Way>, E>,
    ) -> Result<Option<Arrival>, E> {
        self.update_sliced(dt, mode, me, job, contact, learnt, false,
            &mut |request| plan(request).map(std::task::Poll::Ready))
    }

    /// Source walkTo advances an existing search even if the player
    /// rejoins the previous line while the replacement is still pending.
    #[allow(clippy::too_many_arguments)]
    pub fn update_sliced<E: From<NetworkError>>(
        &mut self,
        dt: f64,
        mode: Mode,
        me: Point,
        job: Option<Point>,
        contact: Contact,
        learnt: usize,
        continuing_walk: bool,
        plan: &mut impl FnMut(Request) -> Result<std::task::Poll<Option<Way>>, E>,
    ) -> Result<Option<Arrival>, E> {
        if !dt.is_finite() || dt < 0. || dt > 0.1 || !valid(me) || job.is_some_and(|p| !valid(p)) {
            return Err(NetworkError::Invalid("navigation frame").into());
        }
        self.arrow_offset = (self.arrow_offset - dt * 0.9) % 1.;
        let moved = match (job, self.job) {
            (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]) > 5.,
            (a, b) => a != b,
        };
        if moved {
            self.job = job;
            self.quiet = false;
            self.here = false;
        }
        if mode.walking() != self.walking {
            self.drop_way();
        }
        self.walking = mode.walking();
        self.driving = mode.driving();
        let Some(to) = self.target() else {
            self.drop_way();
            return Ok(None);
        };
        let (goal, is_job) = (to.point, to.job);
        let distance = (goal[0] - me[0]).hypot(goal[1] - me[1]);
        let arrive = if self.walking { 7. } else { 25. };
        let at_path_end = self.way.as_ref().is_some_and(|w| {
            w.nearest_path()
                && w.line()
                    .pts()
                    .last()
                    .is_some_and(|p| (me[0] - p[0]).hypot(me[1] - p[1]) < 2.5)
                && w.line().length() - self.station < 5.
        });
        let exchange = self.walking && is_job && !matches!(contact, Contact::None);
        if exchange {
            self.here = matches!(contact, Contact::Exchange);
        }
        let arrived = if exchange {
            self.here
        } else if !self.walking {
            distance < arrive
        } else {
            at_path_end
                || distance < arrive
                    && (distance < 2.5
                        || self
                            .way
                            .as_ref()
                            .is_some_and(|w| w.reached() && w.line().length() - self.station < 12.))
        };
        if arrived {
            let out = if is_job {
                self.here = true;
                None
            } else {
                self.goal = None;
                Some(if at_path_end {
                    Arrival::NearestFootpath
                } else {
                    Arrival::Picked
                })
            };
            self.drop_way();
            return Ok(out);
        }
        if is_job && self.here && distance > arrive * 2.5 {
            self.here = false;
        }
        if (!self.driving && !self.walking)
            || (is_job && (self.here || (self.walking && matches!(contact, Contact::None))))
        {
            self.drop_way();
            return Ok(None);
        }
        if let Some(w) = &self.way {
            if w.line().pts().len() > crate::routing::SearchLimits::DIRECTIONS.line_points {
                return Err(NetworkError::Limit("navigation progress points").into());
            }
            let p = project(
                w.line(),
                me[0],
                me[1],
                self.station - if self.walking { 12. } else { 20. },
                self.station + if self.walking { 32. } else { 60. },
            );
            if if self.walking { p.d <= 7. } else { p.d < 14. } {
                self.station = p.s;
                self.off = 0.;
            } else {
                self.off += dt;
            }
        }
        self.wait -= dt;
        self.age += dt;
        let stale = if self.walking {
            self.way.is_none()
                || self.off > 0.8
                || self
                    .planned
                    .is_none_or(|p| (goal[0] - p[0]).hypot(goal[1] - p[1]) > 2.)
                || self
                    .way
                    .as_ref()
                    .is_some_and(|w| !w.reached() && learnt != self.learnt)
        } else {
            self.way.is_none()
                || self.off > 1.2
                || self
                    .planned
                    .is_none_or(|p| (goal[0] - p[0]).hypot(goal[1] - p[1]) > 5.)
                || self.way.as_ref().is_some_and(|w| {
                    !w.reached()
                        && (w.line().length() - self.station < 40.
                            || learnt != self.learnt
                                && (w.line().length() - self.station < 300. || self.age > 3.))
                })
        };
        if (self.walking && continuing_walk) || (stale && self.wait <= 0.) {
            // walkTo snapshots both the endpoint and graph count when
            // starting the generator. Growth during a yield must still
            // make an unfinished result stale after the retry delay.
            let (goal, learnt) = if self.walking && continuing_walk && let Some(pin) = self.planned {
                (pin, self.learnt)
            } else {
                (goal, learnt)
            };
            let request = match mode {
                Mode::Driving(from) => Request::Drive { from, goal },
                Mode::Walking(from) => Request::Walk { from, goal },
                Mode::Other => unreachable!(),
            };
            let std::task::Poll::Ready(way) = plan(request)? else {
                if !self.walking {
                    return Err(NetworkError::Invalid("driving plan cannot yield").into());
                }
                self.planned = Some(goal);
                self.learnt = learnt;
                return Ok(None);
            };
            if way
                .as_ref()
                .is_some_and(|w| matches!(w, Way::Walk(_)) != self.walking)
            {
                return Err(NetworkError::Invalid("navigation plan role").into());
            }
            self.wait = if self.walking {
                if way.is_some() { 1.5 } else { 3. }
            } else if way.is_some() {
                1.
            } else {
                2.
            };
            self.way = way;
            self.planned = Some(goal);
            self.learnt = learnt;
            self.station = 0.;
            self.off = 0.;
            self.age = 0.;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        network::{DriveGraph, RawStreetEdge},
        routing::{SearchLimits, find_way},
    };
    fn goal(point: Point) -> Goal {
        Goal::new(point, "Actual chosen place".into()).unwrap()
    }
    // R1192A footgatecontrol-1797639576152, revision 41. Preserve the
    // recorded centreline as one test edge. WalkingSearch owns the result
    // and decides whether to append the separate 6.46 m pin connector.
    const START: Point = [-4483.196764467864, 1277.6469181134466];
    const DOOR: Point = [-4475.224202684726, 1274.585539608232];
    const PIN: Point = [-4398.8, 1187.7];
    const PATH: [Point; 12] = [
        [-4476.066659576017, 1278.964362324792],
        [-4470.07, 1246.51], [-4477.65, 1244.8], [-4468.57, 1186.66],
        [-4467.69, 1182.53], [-4466.78, 1181.93], [-4465.77, 1181.72],
        [-4465.55, 1180.37], [-4464.59, 1174.55], [-4463.89, 1170.36],
        [-4463.62, 1168.66], [-4397.580527153479, 1181.3575865157518],
    ];
    fn spot([x, y]: Point) -> WalkSpot {
        WalkSpot { x, y, level: Some(0) }
    }
    fn andel_way(points: &[Point], pin_access: bool) -> Way {
        andel_way_from(START, points, pin_access)
    }
    fn andel_way_from(from: Point, points: &[Point], pin_access: bool) -> Way {
        use crate::{network::WalkGraph, routing::{WalkingSearch, WalkingStep}};
        let mut graph = WalkGraph::default();
        let edge: RawStreetEdge = serde_json::from_value(serde_json::json!({
            "id":"andel", "u":"a", "v":"b", "pts":points, "hw":"footway", "width":2
        })).unwrap();
        let _batch = graph.add_batch(vec![edge]).unwrap();
        let mut search = WalkingSearch::new(spot(from), spot(PIN), SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&graph,
            &mut |_, _| graph.edges().to_vec(), &mut |_, b, _| b != PIN || pin_access,
            &mut || 0.).unwrap() else { panic!("expected retained footpath") };
        Way::Walk(way)
    }
    fn walking_state(way: Way) -> State {
        let mut state = State::default();
        state.pick(Some(goal(PIN)));
        let mut pending = Some(way);
        assert_eq!(state.update(0., Mode::Walking(spot(START)), START, None, Contact::None, 1,
            &mut |_| Ok::<_, NetworkError>(pending.take())).unwrap(), None);
        assert!(pending.is_none());
        state
    }
    fn retain(state: &mut State, dt: f64, me: Point, count: usize) -> Option<Arrival> {
        state.update(dt, Mode::Walking(spot(me)), me, None, Contact::None, count,
            &mut |_| -> Result<Option<Way>, NetworkError> { panic!("unexpected replan") }).unwrap()
    }

    fn west_points() -> Vec<Point> {
        let mut west = vec![
            [-4496.956601047202, 1270.4587135792167],
            [-4491.9, 1243.83], [-4483.15, 1184.3], [-4480.85, 1184.66],
            [-4475.55, 1185.53], [-4470.47, 1186.37],
        ];
        west.extend_from_slice(&PATH[3..]);
        west
    }

    #[test]
    fn west_connector_retries_while_stationary_but_not_after_rejoining() {
        // R1195A footatomiccontrol and footatomicreplay both retained the
        // east line. These are hypothetical samples on the separately
        // queried west geometry, not evidence that the connector is clear.
        let west = west_points();
        let delta = [west[0][0] - DOOR[0], west[0][1] - DOOR[1]];
        let gap = delta[0].hypot(delta[1]);
        assert!((gap - 22.120755675588697).abs() < 1e-8);
        let dt = 1. / 60.;
        for advancing in [false, true] {
            let mut s = State::default();
            s.pick(Some(goal(PIN)));
            let mut requests = Vec::new();
            for tick in 0..=273 {
                let fraction = if advancing { (f64::from(tick) * 6. * dt / gap).min(1.) } else { 0. };
                let me = [DOOR[0] + fraction * delta[0], DOOR[1] + fraction * delta[1]];
                let arrival = s.update(dt, Mode::Walking(spot(me)), me, None, Contact::None, 1,
                    &mut |request| {
                        let Request::Walk { from, goal } = request else { panic!("expected walk") };
                        assert_eq!(([from.x, from.y], goal), (me, PIN));
                        requests.push(tick);
                        Ok::<_, NetworkError>(Some(andel_way_from(me, &west, true)))
                    }).unwrap();
                assert_eq!(arrival, None);
                assert_eq!(s.target().unwrap().point, PIN);
                let way = s.drawn().unwrap();
                assert!(way.reached() && !way.nearest_path());
                assert!((way.line().length() - 195.3319316198525).abs() < 1e-8);
                if tick == 90 {
                    // Repeated binary64 subtraction leaves a positive
                    // remainder at 90 ticks, just as in Source walkTo.
                    assert!(s.off > 0.8 && s.wait() > 0. && s.wait() < 1e-12);
                }
                if tick == 91 {
                    assert_eq!((s.off, s.wait()), (0., 1.5));
                }
                if advancing && (tick == 151 || tick == 152) {
                    let projection = project(way.line(), me[0], me[1], -12., 32.);
                    assert!(s.wait() > 0.);
                    if tick == 151 {
                        assert!(projection.d > 7. && s.off > 0.8);
                    } else {
                        assert!(projection.d <= 7.);
                        assert_eq!(s.off, 0.);
                    }
                }
            }
            if advancing {
                assert_eq!(requests, [0, 91]);
                assert!(s.wait() < 0. && s.off == 0.);
            } else {
                assert_eq!(requests, [0, 91, 182, 273]);
            }
        }
    }

    #[test]
    fn andel_fresh_west_query_does_not_replace_retained_east_guidance() {
        use crate::{network::WalkGraph, routing::{TurnKind, WalkingSearch, WalkingStep}};
        // R1194A footjunctioncontrol-1797643405962, junction-164 and
        // junction-164-fresh. Rebuild each recorded line independently,
        // splitting at its turns. This tests ownership, not why a particular
        // connector passed the world access probes.
        fn query(from: Point, points: &[Point], joins: &[usize]) -> Way {
            let mut graph = WalkGraph::default();
            let edges: Vec<RawStreetEdge> = joins.windows(2).map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                serde_json::from_value(serde_json::json!({
                    "id":format!("{a}-{b}"), "u":a.to_string(), "v":b.to_string(),
                    "pts":&points[a..=b], "hw":"footway", "width":2
                })).unwrap()
            }).collect();
            let _batch = graph.add_batch(edges).unwrap();
            let mut search = WalkingSearch::new(spot(from), spot(PIN), SearchLimits::default()).unwrap();
            let WalkingStep::Complete(Some(way)) = search.resume(&graph,
                &mut |_, _| graph.edges().to_vec(), &mut |_, _, _| true, &mut || 0.).unwrap()
                else { panic!("expected recorded walking line") };
            assert!(way.reached() && !way.nearest_path());
            assert_eq!(way.line().pts().len(), points.len() + 1);
            Way::Walk(way)
        }
        let west = west_points();
        let west_query = || query(DOOR, &west, &[0, 2, 6, 9, 13, 14]);
        let mut state = walking_state(query(START, &PATH, &[0, 6, 10, 11]));
        let dt = 1. / 60.;
        // Age the retained plan at the recorded pose without steering.
        for _ in 0..164 { assert_eq!(retain(&mut state, dt, DOOR, 1), None); }
        let before = (state.station(), state.off, state.wait(), state.planned, state.learnt);
        assert!((before.0 - 4.459007179126977).abs() < 1e-8);
        assert_eq!(before.1, 0.);
        assert!((before.2 + 1.2333333333333336).abs() < 1e-8);

        let fresh = west_query();
        assert!((fresh.line().length() - 195.3319316198525).abs() < 1e-8);
        assert_eq!(fresh.turns()[0].kind, TurnKind::Left);
        assert!((fresh.turns()[0].at - 87.27418980320938).abs() < 1e-8);
        let retained = state.drawn().unwrap();
        assert!((retained.line().length() - 192.90679403335946).abs() < 1e-8);
        assert_eq!(retained.turns()[0].kind, TurnKind::Right);
        assert!((retained.turns()[0].at - 105.96328441145678).abs() < 1e-8);
        assert_eq!((state.station(), state.off, state.wait(), state.planned, state.learnt), before);
        assert_eq!(retain(&mut state, dt, DOOR, 1), None);
        assert_eq!(state.station(), before.0);

        state.pick(None);
        assert!(state.target().is_none() && state.drawn().is_none() && state.planned.is_none());
        assert_eq!((state.station(), state.off, state.wait()), (0., 0., 0.));
        state.pick(Some(goal(PIN)));
        state.update(dt, Mode::Walking(spot(DOOR)), DOOR, None, Contact::None, 1,
            &mut |request| {
                let Request::Walk { from, goal } = request else { panic!("expected walking request") };
                assert_eq!(([from.x, from.y], goal), (DOOR, PIN));
                Ok::<_, NetworkError>(Some(west_query()))
            }).unwrap();
        let line = state.drawn().unwrap().line();
        assert_eq!(line.pts(), fresh.line().pts());
        let p = project(line, DOOR[0], DOOR[1], -12., 32.);
        assert!((p.d - 22.120755675588697).abs() < 1e-8);
        assert_eq!((state.station(), state.off, state.wait()), (0., 0., 1.5));
        assert_eq!(retain(&mut state, dt, DOOR, 1), None);
        assert_eq!((state.station(), state.off, state.wait()), (0., dt, 1.5 - dt));
        state.pick(Some(goal(PIN)));
        assert!(state.drawn().is_none() && state.planned.is_none());
        assert_eq!((state.station(), state.off, state.wait()), (0., 0., 0.));
    }

    #[test]
    fn andel_doorstep_stall_is_on_the_reached_line_even_after_graph_growth() {
        let way = andel_way(&PATH, true);
        assert!(way.reached() && !way.nearest_path());
        assert!((way.line().length() - 192.90679403335946).abs() < 1e-8);
        let mut state = walking_state(way);
        // Pose samples only. Movement and the doorstep stencil belong to
        // the player/world owners, not to the navigation progress rule.
        // Age the retry clock, then use the recorded poses from t160.
        for _ in 0..159 {
            assert_eq!(retain(&mut state, 1. / 60., PATH[0], 1), None);
        }
        for (x, station) in [
            (-4475.261710654707, 4.452192113290082),
            (-4475.242956699947, 4.455599640715719),
        ] {
            assert_eq!(retain(&mut state, 1. / 60., [x, DOOR[1]], 1), None);
            assert!((state.station() - station).abs() < 1e-8);
        }
        for _ in 162..=405 {
            assert_eq!(retain(&mut state, 1. / 60., DOOR, 1), None);
        }
        assert!((state.station() - 4.459007179126977).abs() < 1e-8);
        assert!((state.wait() + 5.25).abs() < 1e-8);
        assert_eq!(state.off, 0.);
        assert_eq!(retain(&mut state, 0., DOOR, 2), None);
        assert_eq!(state.target().unwrap().point, PIN);

        // West of the start the nearest point is the first endpoint.
        // Exactly 7 m resets the timer, exactly 0.8 s does not replan.
        let outside = [PATH[0][0] - 7.01, PATH[0][1]];
        let boundary = [PATH[0][0] - 7., PATH[0][1]];
        let reach_threshold = |s: &mut State| {
            for _ in 0..8 { assert_eq!(retain(s, 0.09375, outside, 2), None); }
            assert_eq!(retain(s, 0.05, outside, 2), None);
            assert_eq!(s.off, 0.8);
        };
        reach_threshold(&mut state);
        assert_eq!(retain(&mut state, 0., boundary, 2), None);
        assert_eq!(state.off, 0.);
        assert_eq!(retain(&mut state, 0., DOOR, 2), None);
        reach_threshold(&mut state);
        let mut calls = 0;
        state.update(0.01, Mode::Walking(spot(outside)), outside, None, Contact::None, 2,
            &mut |_| { calls += 1; Ok::<_, NetworkError>(None) }).unwrap();
        assert_eq!((calls, state.wait()), (1, 3.));
    }

    #[test]
    fn andel_reached_east_switches_to_west_only_after_sustained_departure() {
        // R1213A pinandel-1797679939872, path2 and sampled poses at
        // t337, 386, 398, 446 and 458. Repeat poses to isolate walkTo's
        // clock. These are not inferred per-tick inputs or wall clearance.
        let stalled = [-4475.309501878413, 1274.5195668755948];
        let inside = [-4481.325795892408, 1273.394047982217];
        let outside = [-4482.799168028461, 1273.1126682588686];
        let request_at = [-4488.692656572675, 1271.9871493654748];
        let rejoined = [-4490.166028708729, 1271.7057696421264];
        let mut west = west_points();
        west[0] = [-4496.9474780943965, 1270.4106709325902];
        let dt = 1. / 60.;
        let mut s = walking_state(andel_way(&PATH, true));
        for _ in 0..103 {
            assert_eq!(retain(&mut s, dt, stalled, 1), None);
        }
        let fresh = andel_way_from(stalled, &west, true);
        assert!(fresh.reached() && s.wait() < 0.);
        // Counts model growth, not the receipt's navigation revisions.
        for _ in 0..20 {
            assert_eq!(retain(&mut s, dt, stalled, 2), None);
        }
        assert!((s.station() - 4.508383210748825).abs() < 1e-8);
        assert_eq!(retain(&mut s, dt, inside, 2), None);
        assert!((s.station() - 4.522028062072431).abs() < 1e-8);
        let station = s.station();
        // Like JS Number, repeated f64 additions cross strict > .8 on
        // addition 48. The exact .8 boundary is tested separately.
        for _ in 0..47 {
            assert_eq!(retain(&mut s, dt, outside, 2), None);
        }
        assert!(s.off <= 0.8 && s.off + dt > 0.8);
        assert_eq!((s.station(), s.learnt), (station, 1));
        assert!(s.drawn().unwrap().reached());
        assert!((s.drawn().unwrap().line().length() - 192.90679403335946).abs() < 1e-8);
        let arrival = s.update(dt, Mode::Walking(spot(request_at)), request_at, None,
            Contact::None, 2, &mut |request| {
                let Request::Walk { from, goal } = request else { panic!("expected walk") };
                assert_eq!(([from.x, from.y], goal), (request_at, PIN));
                Ok::<_, NetworkError>(Some(andel_way_from(request_at, &west, true)))
            }).unwrap();
        assert_eq!(arrival, None);
        assert_eq!(s.target().unwrap().point, PIN);
        assert_eq!((s.station(), s.off, s.wait(), s.learnt), (0., 0., 1.5, 2));
        let line = s.drawn().unwrap().line();
        assert!((project(line, request_at[0], request_at[1], -12., 32.).d - 8.40400872231945).abs() < 1e-8);
        assert_eq!(retain(&mut s, dt, request_at, 2), None);
        assert_eq!(s.off, dt);
        assert_eq!(retain(&mut s, dt, rejoined, 2), None);
        assert_eq!(s.off, 0.);
    }

    #[test]
    fn andel_unfinished_line_needs_growth_and_an_expired_retry_delay() {
        let way = andel_way(&PATH[..11], false);
        assert!(!way.reached() && !way.nearest_path());
        let mut state = walking_state(way);
        for _ in 0..16 { assert_eq!(retain(&mut state, 0.1, DOOR, 1), None); }
        assert!(state.wait() < 0.);
        let mut ready = Some(andel_way(&PATH, true));
        state.update(0., Mode::Walking(spot(DOOR)), DOOR, None, Contact::None, 2,
            &mut |_| Ok::<_, NetworkError>(ready.take())).unwrap();
        assert!(ready.is_none() && state.way().unwrap().reached());
        assert_eq!(state.wait(), 1.5);
    }

    #[test]
    fn unfinished_walk_remembers_graph_growth_during_a_yield() {
        use crate::{network::WalkGraph, routing::{WalkingSearch, WalkingStep}};
        use std::task::Poll;

        let mut graph = WalkGraph::default();
        let edge = |id: &str, pts: &[Point]| -> RawStreetEdge {
            serde_json::from_value(serde_json::json!({
                "id":id, "u":format!("{id}a"), "v":format!("{id}b"),
                "pts":pts, "hw":"footway", "width":2
            })).unwrap()
        };
        let _first = graph.add_batch(vec![edge("partial", &PATH[..11])]).unwrap();
        let mut state = State::default();
        state.pick(Some(goal(PIN)));
        let mode = Mode::Walking(spot(START));
        let mut search = WalkingSearch::new(spot(START), spot(PIN), SearchLimits::default()).unwrap();
        let mut clock = 0.;
        let first = graph.count() as usize;
        state.update_sliced(0., mode, START, None, Contact::None, first, false, &mut |_| {
            let step = search.resume(&graph, &mut |_, _| graph.edges().to_vec(),
                &mut |_, _, _| true, &mut || { clock += 2.; clock })?;
            assert!(matches!(step, WalkingStep::Yield));
            Ok::<_, NetworkError>(Poll::Pending)
        }).unwrap();
        let _growth = graph.add_batch(vec![edge("other", &[[0., 0.], [10., 0.]])]).unwrap();
        let grown = graph.count() as usize;
        assert!(grown > first);
        state.update_sliced(0., mode, START, None, Contact::None, grown, true, &mut |_| {
            let WalkingStep::Complete(Some(way)) = search.resume(&graph,
                &mut |_, _| graph.edges().to_vec(), &mut |_, _, _| true, &mut || 0.)?
                else { panic!("expected unfinished walking line") };
            assert!(!way.reached());
            Ok::<_, NetworkError>(Poll::Ready(Some(Way::Walk(way))))
        }).unwrap();
        assert_eq!(state.learnt, first);
        // Sixteen exact binary intervals reach the normal 1.5 s delay.
        for _ in 0..15 { assert_eq!(retain(&mut state, 0.09375, DOOR, grown), None); }
        let mut calls = 0;
        state.update(0.09375, Mode::Walking(spot(DOOR)), DOOR, None, Contact::None, grown,
            &mut |_| { calls += 1; Ok::<_, NetworkError>(None) }).unwrap();
        assert_eq!((calls, state.learnt), (1, grown));
    }

    #[test]
    fn andel_arrival_uses_the_previous_station_and_the_real_connector() {
        for access in [false, true] {
            let way = andel_way(&PATH, access);
            assert!(way.reached());
            assert_eq!(way.nearest_path(), !access);
            let mut state = walking_state(way);
            for station in (0..=180).step_by(10) {
                let p = state.way().unwrap().line().at(f64::from(station));
                assert_eq!(retain(&mut state, 0., [p.x, p.y], 1), None);
            }
            let length = state.way().unwrap().line().length();
            let remaining = length - state.station();
            let gap = (PATH[11][0] - PIN[0]).hypot(PATH[11][1] - PIN[1]);
            assert!((gap - 6.458585203322494).abs() < 1e-8);
            // Both lines are reached. The shorter one already qualifies
            // for ordinary pin arrival, but not the nearest-path notice.
            let last = if access {
                assert!((remaining - 12.90679403335946).abs() < 1e-8);
                assert_eq!(retain(&mut state, 0., PATH[11], 1), None);
                assert!((length - state.station() - gap).abs() < 1e-8);
                PIN
            } else {
                assert!((remaining - 6.44820883003698).abs() < 1e-8);
                PATH[11]
            };
            assert_eq!(retain(&mut state, 0., last, 1), Some(Arrival::Picked));
            assert!(state.target().is_none() && state.way().is_none());
            assert_eq!(retain(&mut state, 0., last, 1), None);
        }
    }

    #[test]
    fn andel_nearest_path_arrival_requires_less_than_five_metres_previously_remaining() {
        let end = PATH[11];
        // Inside the endpoint radius but outside the 7 m pin radius:
        // only the nearest-path rule can award an arrival here.
        let near = [end[0], end[1] - 1.];
        assert!((near[0] - PIN[0]).hypot(near[1] - PIN[1]) > 7.);
        for (prior, expected) in [(5.01, None), (4.99, Some(Arrival::NearestFootpath))] {
            let way = andel_way(&PATH, false);
            assert!(way.reached() && way.nearest_path());
            let length = way.line().length();
            let mut state = walking_state(way);
            for station in (10..=180).step_by(10).map(f64::from).chain([length - prior]) {
                let p = state.way().unwrap().line().at(station);
                assert!((p.x - PIN[0]).hypot(p.y - PIN[1]) > 7.);
                assert_eq!(retain(&mut state, 0., [p.x, p.y], 1), None);
            }
            assert!((length - state.station() - prior).abs() < 1e-8);
            assert_eq!(retain(&mut state, 0., near, 1), expected);
            if expected.is_none() {
                assert!(length - state.station() < 5.);
                assert_eq!(retain(&mut state, 0., near, 1), Some(Arrival::NearestFootpath));
            }
            assert!(state.target().is_none() && state.way().is_none());
        }
    }

    #[test]
    fn blocked_walking_job_requires_exchange_even_at_path_end_or_inside_pin_radius() {
        let mut state = State::default();
        let sample = |s: &mut State, me: Point, contact: Contact| {
            let arrival = s.update(1. / 60., Mode::Walking(spot(me)), me, Some(PIN), contact, 1,
                &mut |request| {
                    let Request::Walk { goal, .. } = request else { panic!("expected walk") };
                    assert_eq!(goal, PIN);
                    Ok::<_, NetworkError>(Some(andel_way_from(me, &PATH, false)))
                }).unwrap();
            assert_eq!(arrival, None, "job handoff cannot issue a picked arrival");
            assert!(s.target().unwrap().job && s.goal().is_none());
        };
        sample(&mut state, START, Contact::Approach);
        let way = state.drawn().unwrap();
        assert!(way.reached() && way.nearest_path());
        let length = way.line().length();
        let back = way.line().at(length - 2.);
        for station in (10..=180).step_by(10) {
            let p = state.drawn().unwrap().line().at(f64::from(station));
            sample(&mut state, [p.x, p.y], Contact::Approach);
        }
        // Repeat the endpoint so both the prior station and proximity
        // would qualify a picked nearest-path arrival on the second frame.
        for _ in 0..2 {
            sample(&mut state, PATH[11], Contact::Approach);
            assert!((state.station() - length).abs() < 1e-8);
            assert!(!state.here() && state.drawn().is_some());
        }
        let close = [PIN[0], PIN[1] + 2.49];
        sample(&mut state, close, Contact::Approach);
        assert!(!state.here() && state.drawn().is_some());
        sample(&mut state, close, Contact::Exchange);
        assert!(state.here() && state.drawn().is_none());

        // Still inside 7 m and well inside the normal 17.5 m departure
        // threshold. Losing exchange eligibility alone restores guidance.
        assert!((back.x - PIN[0]).hypot(back.y - PIN[1]) < 7.);
        sample(&mut state, [back.x, back.y], Contact::Approach);
        assert!(!state.here());
        let resumed = state.drawn().unwrap();
        assert!(resumed.nearest_path() && (resumed.line().length() - 2.).abs() < 1e-8);
    }

    #[test]
    fn manual_pin_overrides_job_exchange_and_only_the_pick_announces_arrival() {
        let mut s = State::default();
        let update = |s: &mut State, me: Point, contact: Contact| {
            s.update(0., Mode::Walking(spot(me)), me, Some(PIN), contact, 1,
                &mut |request| {
                    let Request::Walk { goal, .. } = request else { panic!("expected walk") };
                    assert_eq!(goal, PATH[11]);
                    Ok::<_, NetworkError>(None)
                }).unwrap()
        };
        assert_eq!(update(&mut s, PIN, Contact::Exchange), None);
        assert!(s.here() && s.target().unwrap().job);
        s.pick(Some(goal(PATH[11])));
        // The job is in reach, but the selected point is 6.46 m away
        // without a reached line. Exchange must not complete that pick.
        assert_eq!(update(&mut s, PIN, Contact::Exchange), None);
        assert!(!s.target().unwrap().job);
        assert_eq!(s.planned, Some(PATH[11]));
        assert_eq!(update(&mut s, PATH[11], Contact::Approach), Some(Arrival::Picked));
        assert!(s.goal().is_none() && s.target().unwrap().job);
        assert_eq!(update(&mut s, PIN, Contact::Exchange), None);
        assert!(s.here() && s.drawn().is_none());
    }

    #[test]
    fn moving_job_waits_for_the_original_walk_then_retries_the_latest_pin() {
        use std::task::Poll;
        // Exact binary intervals keep both retry boundaries unambiguous.
        const DT: f64 = 0.09375;
        for (line, intervals) in [(true, 16), (false, 32)] {
            let mut s = State::default();
            let mode = Mode::Walking(spot(START));
            let mut calls = 0;
            let mut job = PIN;
            for slice in 0..4 {
                job = [PIN[0] + 6. * slice as f64, PIN[1]];
                let result = s.update_sliced(DT, mode, START, Some(job), Contact::Approach,
                    1 + slice, slice != 0, &mut |request| {
                        calls += 1;
                        let Request::Walk { goal, .. } = request else { panic!("expected walk") };
                        assert_eq!(goal, PIN);
                        Ok::<_, NetworkError>(if slice < 3 {
                            Poll::Pending
                        } else {
                            Poll::Ready(line.then(|| andel_way(&PATH, true)))
                        })
                    }).unwrap();
                assert_eq!(result, None);
                assert_eq!(s.target().unwrap().point, job);
                assert_eq!((s.planned, s.learnt), (Some(PIN), 1));
                if slice < 3 { assert!(s.wait() <= 0.); }
            }
            assert_eq!(calls, 4);
            assert_eq!(s.way().is_some(), line);
            assert_eq!(s.wait(), if line { 1.5 } else { 3. });

            job[0] += 6.;
            for _ in 1..intervals {
                s.update::<NetworkError>(DT, Mode::Walking(spot(DOOR)), DOOR, Some(job),
                    Contact::Approach, 5, &mut |_| panic!("early retry")).unwrap();
                assert_eq!(s.target().unwrap().point, job);
            }
            assert_eq!(s.wait(), DT);
            s.update_sliced(DT, Mode::Walking(spot(DOOR)), DOOR, Some(job), Contact::Approach,
                5, false, &mut |request| {
                    let Request::Walk { goal, from } = request else { panic!("expected walk") };
                    assert_eq!((goal, [from.x, from.y]), (job, DOOR));
                    Ok::<_, NetworkError>(Poll::Pending)
                }).unwrap();
            assert_eq!((s.planned, s.learnt), (Some(job), 5));
            assert_eq!(s.way().is_some(), line, "keep the prior line until replacement");
        }
    }

    #[test]
    fn pending_walk_cannot_resume_after_mode_loss_pick_or_clear() {
        use std::task::Poll;
        let mut s = State::default();
        let walking = Mode::Walking(spot(START));
        let begin = |s: &mut State, pin: Point, count: usize| {
            s.update_sliced(0., walking, START, None, Contact::None, count, false,
                &mut |request| {
                    let Request::Walk { goal, .. } = request else { panic!("expected walk") };
                    assert_eq!(goal, pin);
                    Ok::<_, NetworkError>(Poll::Pending)
                }).unwrap();
            assert_eq!((s.planned, s.learnt), (Some(pin), count));
        };
        s.pick(Some(goal(PIN)));
        begin(&mut s, PIN, 1);
        // Native takes the cursor before update and drops it when the
        // old walking callback isn't invoked on the mode transition.
        s.update_sliced::<NetworkError>(0., Mode::Other, START, None, Contact::None, 2,
            true, &mut |_| panic!("resumed while not walking")).unwrap();
        assert_eq!(s.planned, None);
        assert_eq!(s.target().unwrap().point, PIN);
        begin(&mut s, PIN, 2);

        // Map pick and clear discard the native cursor before the next
        // update, so neither call advertises a pending continuation.
        s.pick(Some(goal(PATH[6])));
        assert_eq!(s.planned, None);
        begin(&mut s, PATH[6], 3);
        s.pick(None);
        assert_eq!(retain(&mut s, 0.1, START, 4), None);
        assert!(s.target().is_none() && s.planned.is_none() && s.way().is_none());
    }

    #[test]
    fn pin_inside_seven_metres_needs_less_than_twelve_remaining_before_projection() {
        // Axis-aligned last leg makes the previous 12 m station exact.
        let corner = [START[0], PIN[1]];
        let way = andel_way(&[START, corner, PIN], true);
        assert!(way.reached() && !way.nearest_path());
        let length = way.line().length();
        let mut state = walking_state(way);
        assert_eq!(retain(&mut state, 0., corner, 1), None);
        assert_eq!(retain(&mut state, 0., [PIN[0] - 12., PIN[1]], 1), None);
        assert_eq!(length - state.station(), 12.);
        let near = [PIN[0] - 6.94, PIN[1]];
        assert_eq!(retain(&mut state, 0., near, 1), None);
        assert!((length - state.station() - 6.94).abs() < 1e-8);
        assert_eq!(retain(&mut state, 0., near, 1), Some(Arrival::Picked));
        assert_eq!(retain(&mut state, 0., near, 1), None);
    }

    #[test]
    fn moving_job_changes_the_pin_but_not_the_pending_walk() {
        use std::task::Poll;
        let mut s = State::default();
        let mode = Mode::Walking(WalkSpot { x: 0., y: 0., level: Some(0) });
        for (x, continuing) in [(100., false), (110., true)] {
            s.update_sliced(0.01, mode, [0., 0.], Some([x, 0.]), Contact::Approach, 0,
                continuing, &mut |request| {
                    let Request::Walk { goal, .. } = request else { panic!() };
                    assert_eq!(goal, [100., 0.]);
                    Ok::<_, NetworkError>(if continuing { Poll::Ready(None) } else { Poll::Pending })
                }).unwrap();
            assert_eq!(s.target().unwrap().point, [x, 0.]);
        }
        assert_eq!(s.wait(), 3.);
    }
    // Synthetic decision frames on the Anděl line. Hold a station four
    // metres before the pin connector (or at the unfinished line's end),
    // then let a real off-route timeout start a replacement that yields.
    fn pending_approach(way: Way) -> (State, Point) {
        use std::task::Poll;
        let reached = way.reached();
        let nearest = way.nearest_path();
        let prior = if reached {
            let p = way.line().at(way.line().cum()[11] - 4.);
            [p.x, p.y]
        } else {
            PATH[10]
        };
        assert!((prior[0] - PIN[0]).hypot(prior[1] - PIN[1]) > 7.);
        let mut state = walking_state(way);
        for station in (10..=180).step_by(10).map(f64::from) {
            if station >= state.way().unwrap().line().length() { break; }
            let p = state.way().unwrap().line().at(station);
            assert_eq!(retain(&mut state, 0., [p.x, p.y], 1), None);
        }
        for _ in 0..16 {
            assert_eq!(retain(&mut state, 0.1, prior, 1), None);
        }
        let outside = [-4400.008578443093, 1172.602329562019];
        for _ in 0..8 {
            assert_eq!(retain(&mut state, 0.1, outside, 1), None);
        }
        let mut started = false;
        assert_eq!(state.update_sliced(0.1, Mode::Walking(spot(outside)), outside, None,
            Contact::None, 1, false, &mut |_| {
                started = true;
                Ok::<_, NetworkError>(Poll::Pending)
            }).unwrap(), None);
        assert!(started);
        let retained = state.way().unwrap();
        assert_eq!((retained.reached(), retained.nearest_path()), (reached, nearest));
        let remaining = retained.line().length() - state.station();
        let expected = if !reached { 0. } else if nearest { 4. } else { 4. + 6.458585203322494 };
        assert!((remaining - expected).abs() < 1e-8);
        (state, outside)
    }

    #[test]
    fn arrival_before_resume_uses_retained_flags_and_clears_the_line() {
        let end = PATH[11];
        // At this point both reached lines qualify for ordinary picked
        // arrival. Only the shorter one also qualifies for nearest, which
        // takes precedence in satnav.ts update.
        let gap = (end[0] - PIN[0]).hypot(end[1] - PIN[1]);
        assert!(gap > 2.5 && gap < 7.);
        for (access, expected) in [(false, Arrival::NearestFootpath), (true, Arrival::Picked)] {
            let (mut state, _) = pending_approach(andel_way(&PATH, access));
            assert_eq!(state.update_sliced::<NetworkError>(0., Mode::Walking(spot(end)), end,
                None, Contact::None, 1, true, &mut |_| panic!("arrival precedes resume")).unwrap(),
                Some(expected));
            assert!(state.way().is_none() && state.goal().is_none() && state.planned.is_none());
            assert_eq!((state.station(), state.wait(), state.off), (0., 0., 0.));
            assert_eq!(retain(&mut state, 0., end, 1), None);
        }
    }

    #[test]
    fn resumed_walk_changes_arrival_only_on_the_next_decision() {
        use std::task::Poll;
        let end = PATH[11];
        for access in [false, true] {
            for unfinished in [false, true] {
                let old = if unfinished { andel_way(&PATH[..11], false) } else { andel_way(&PATH, !access) };
                let (mut state, outside) = pending_approach(old);
                // The unfinished line has zero remaining but cannot credit
                // the 6.46 m gap. A reached line must resume outside first.
                let me = if unfinished { end } else { outside };
                let mut replacement = Some(andel_way_from(outside, &PATH, access));
                assert_eq!(state.update_sliced(0., Mode::Walking(spot(me)), me, None,
                    Contact::None, 1, true, &mut |_| Ok::<_, NetworkError>(Poll::Ready(replacement.take())))
                    .unwrap(), None);
                assert!(replacement.is_none() && state.goal().is_some());
                let way = state.way().unwrap();
                assert!(way.reached());
                assert_eq!(way.nearest_path(), !access);
                assert_eq!(state.station(), 0.);
                let remaining = if access { 12. } else { 5. };
                assert!(way.line().length() < remaining);
                let expected = if access { Arrival::Picked } else { Arrival::NearestFootpath };
                assert_eq!(retain(&mut state, 0., end, 1), Some(expected));
                assert!(state.way().is_none() && state.target().is_none());
            }
        }
    }


    #[test]
    fn pending_walk_has_no_retry_penalty_and_arrival_preempts_resume() {
        use std::task::Poll;
        let mut s = State::default();
        let mode = Mode::Walking(WalkSpot { x: 0., y: 0., level: Some(0) });
        s.pick(Some(goal([100., 0.])));
        for continuing in [false, true] {
            s.update_sliced(0.01, mode, [0., 0.], None, Contact::None, 0, continuing,
                &mut |_| Ok::<_, NetworkError>(Poll::Pending)).unwrap();
            assert!(s.wait() <= 0.);
        }
        s.update_sliced(0.01, mode, [0., 0.], None, Contact::None, 0, true,
            &mut |_| Ok::<_, NetworkError>(Poll::Ready(None))).unwrap();
        assert_eq!(s.wait(), 3.);
        s.pick(Some(goal([50., 0.])));
        s.update_sliced(0.01, mode, [0., 0.], None, Contact::None, 0, false,
            &mut |_| Ok::<_, NetworkError>(Poll::Pending)).unwrap();
        assert_eq!(s.update_sliced::<NetworkError>(0.01, mode, [49., 0.], None, Contact::None,
            0, true, &mut |_| panic!("already arrived")).unwrap(), Some(Arrival::Picked));
    }
    #[test]
    fn picked_priority_quiet_job_refresh_and_source_arrival_are_distinct() {
        let mut s = State::default();
        let mut never =
            |_| -> Result<Option<Way>, NetworkError> { panic!("other mode must not plan") };
        s.pick(Some(goal([100., 0.])));
        s.update(
            0.,
            Mode::Other,
            [0., 0.],
            Some([1000., 0.]),
            Contact::None,
            0,
            &mut never,
        )
        .unwrap();
        assert!(!s.target().unwrap().job);
        s.pick(None);
        assert!(s.target().is_none() && s.quiet());
        s.update(
            0.,
            Mode::Other,
            [0., 0.],
            Some([1004., 0.]),
            Contact::None,
            0,
            &mut never,
        )
        .unwrap();
        assert!(s.target().is_none());
        s.update(
            0.,
            Mode::Other,
            [0., 0.],
            Some([1006., 0.]),
            Contact::None,
            0,
            &mut never,
        )
        .unwrap();
        assert_eq!(s.target().unwrap().point, [1006., 0.]);
        assert!(s.target().unwrap().job);
        s.pick(Some(goal([24.999, 0.])));
        assert_eq!(
            s.update(
                0.,
                Mode::Other,
                [0., 0.],
                None,
                Contact::None,
                0,
                &mut never
            )
            .unwrap(),
            Some(Arrival::Picked)
        );
        assert!(s.goal().is_none());
        s.pick(Some(goal([3., 0.])));
        let mode = Mode::Walking(WalkSpot {
            x: 0.,
            y: 0.,
            level: Some(0),
        });
        s.update(0., mode, [0., 0.], None, Contact::None, 0, &mut |_| {
            Ok::<_, NetworkError>(None)
        })
        .unwrap();
        assert!(
            s.goal().is_some(),
            "walking7m requires a reached path or actual2.5m proximity"
        );
        assert_eq!(
            s.update(
                0.,
                mode,
                [0.501, 0.],
                None,
                Contact::None,
                0,
                &mut |_| Ok::<_, NetworkError>(None)
            )
            .unwrap(),
            Some(Arrival::Picked)
        );
        assert!(Goal::new([f64::NAN, 0.], "bad".into()).is_err());
    }
    #[test]
    fn drive_graph_growth_only_replans_an_unfinished_route_at_source_boundaries() {
        // satnav.ts: graph growth alone never invalidates a reached, on-course way.
        // Exact binary frame intervals isolate wait <= 0 and age > 3.
        const DT: f64 = 1. / 16.;
        for (pin_x, x, retry_frame) in [
            (240., 21., None),     // Reached, less than 300 m remaining.
            (600., 21., Some(16)), // Unfinished, 299 m left: wait expires at 1 s.
            (600., 20., Some(49)), // Exactly 300 m left: age must exceed 3 s.
        ] {
            let mut graph = DriveGraph::default();
            let edge = |id: &str, u: &str, v: &str, start: f64, end: f64| -> RawStreetEdge {
                serde_json::from_value(serde_json::json!({
                    "id": id, "u": u, "v": v, "pts": [[start, 0.], [end, 0.]],
                    "hw": "residential", "width": 6, "lanes": 2
                })).unwrap()
            };
            let _first = graph.add_batch(vec![edge("a", "0", "1", 0., 320.)]).unwrap();
            let initial = graph.count() as usize;
            let y = graph.edges()[0].path().pts()[0][1];
            let pin = [pin_x, y];
            let mut state = State::default();
            state.pick(Some(goal(pin)));
            let mut plans = Vec::new();
            let step = |state: &mut State, graph: &DriveGraph, x: f64, plans: &mut Vec<usize>| {
                let driver = Driver { x, y, h: 0. };
                let count = graph.count() as usize;
                let arrival = state.update(
                    DT, Mode::Driving(driver), [x, y], None, Contact::None, count,
                    &mut |request| {
                        let Request::Drive { from, goal } = request else { panic!() };
                        assert_eq!(goal, pin);
                        plans.push(count);
                        find_way(
                            graph, &mut |_, _| graph.edges().to_vec(),
                            from, goal, SearchLimits::default(),
                        ).map(|way| way.map(Way::Drive))
                    },
                ).unwrap();
                assert!(arrival.is_none());
                assert_eq!(state.goal().unwrap().point(), pin);
                assert_eq!(state.off, 0.);
            };
            step(&mut state, &graph, 0., &mut plans);
            assert_eq!(plans, vec![initial]);
            assert_eq!(state.way().unwrap().reached(), retry_frame.is_none());
            assert_eq!(state.wait(), 1.);
            let original = state.way().unwrap().line().pts().to_vec();

            let _second = graph.add_batch(vec![edge("b", "1", "2", 320., 640.)]).unwrap();
            let grown = graph.count() as usize;
            assert!(grown > initial);
            for frame in 1_i32..=64 {
                let position = (1.5 * f64::from(frame)).min(x);
                step(&mut state, &graph, position, &mut plans);
                let way = state.way().unwrap();
                if retry_frame.is_some_and(|at| frame >= at) {
                    assert_eq!(plans.as_slice(), &[initial, grown]);
                    assert!(way.reached());
                    assert_eq!(state.learnt, grown);
                    if retry_frame == Some(frame) {
                        assert_eq!((state.station(), state.wait()), (0., 1.));
                    }
                } else {
                    assert_eq!(plans.as_slice(), &[initial]);
                    assert_eq!(state.learnt, initial);
                    assert_eq!(way.reached(), retry_frame.is_none());
                    assert_eq!(way.line().pts(), original.as_slice());
                    assert!((state.station() - position).abs() < 1e-9);
                    assert_eq!(state.wait(), 1. - f64::from(frame) * DT);
                    if retry_frame.is_some() && position == x {
                        assert_eq!(way.line().length() - state.station(), 320. - x);
                    }
                }
            }
        }
    }

    #[test]
    fn actual_owned_drive_plan_is_retained_and_unready_does_not_replace_goal() {
        let mut graph = DriveGraph::default();
        let rows:Vec<RawStreetEdge>=serde_json::from_value(serde_json::json!([
            {"id":"a","u":"0","v":"1","pts":[[0.,0.],[150.,0.]],"hw":"residential","width":6,"lanes":2},
            {"id":"b","u":"1","v":"2","pts":[[150.,0.],[150.,150.]],"hw":"residential","width":6,"lanes":2}
        ])).unwrap();
        let _batch = graph.add_batch(rows).unwrap();
        let before = graph.budget().usage().bytes;
        let mut s = State::default();
        s.pick(Some(goal([150., 140.])));
        let driver = Driver {
            x: 0.,
            y: 0.,
            h: 0.,
        };
        let mode = Mode::Driving(driver);
        assert!(
            s.update(
                1. / 60.,
                mode,
                [0., 0.],
                None,
                Contact::None,
                graph.count() as usize,
                &mut |_| Err::<Option<Way>, _>(NetworkError::Invalid(
                    "actual metadata unavailable"
                ))
            )
            .is_err()
        );
        assert!(s.goal().is_some() && s.way().is_none());
        let mut plans = 0;
        s.update(
            1. / 60.,
            mode,
            [0., 0.],
            None,
            Contact::None,
            graph.count() as usize,
            &mut |r| {
                let Request::Drive { from, goal } = r else {
                    panic!()
                };
                plans += 1;
                Ok::<_, NetworkError>(
                    find_way(
                        &graph,
                        &mut |_, _| graph.edges().to_vec(),
                        from,
                        goal,
                        SearchLimits::default(),
                    )?
                    .map(Way::Drive),
                )
            },
        )
        .unwrap();
        assert_eq!(plans, 1);
        assert!(s.way().is_some());
        assert!(graph.budget().usage().bytes > before);
        let memory = graph.budget().usage().bytes;
        for _ in 0..30 {
            s.update(
                1. / 60.,
                mode,
                [10., 0.],
                None,
                Contact::None,
                graph.count() as usize,
                &mut |_| -> Result<Option<Way>, NetworkError> {
                    panic!("retained Source path must not plan every tick")
                },
            )
            .unwrap();
        }
        assert!(s.station() > 0.);
        assert_eq!(graph.budget().usage().bytes, memory);
        s.pick(None);
        assert_eq!(graph.budget().usage().bytes, before);
    }
    #[test]
    fn source_signal_reads_the_retained_driving_line_only() {
        use crate::{indicators::Side, routing::TurnKind};
        let mut graph = DriveGraph::default();
        let rows:Vec<RawStreetEdge>=serde_json::from_value(serde_json::json!([
            {"id":"a","u":"0","v":"1","pts":[[0.,0.],[150.,0.]],"hw":"residential","width":6,"lanes":2},
            {"id":"b","u":"1","v":"2","pts":[[150.,0.],[150.,150.]],"hw":"residential","width":6,"lanes":2},
            {"id":"c","u":"1","v":"3","pts":[[150.,0.],[300.,0.]],"hw":"residential","width":6,"lanes":2}
        ])).unwrap();
        let _batch = graph.add_batch(rows).unwrap();
        let mut s = State::default();
        s.pick(Some(goal([150., 140.])));
        let mut plan = |r: Request| {
            let Request::Drive { from, goal } = r else {
                panic!("driving line only")
            };
            Ok::<_, NetworkError>(
                find_way(
                    &graph,
                    &mut |_, _| graph.edges().to_vec(),
                    from,
                    goal,
                    SearchLimits::default(),
                )?
                .map(Way::Drive),
            )
        };
        let (mut seen_none, mut seen_left) = (false, false);
        for step in 0..26 {
            let x = f64::from(step) * 5.;
            let mode = Mode::Driving(Driver { x, y: 0., h: 0. });
            s.update(1. / 60., mode, [x, 0.], None, Contact::None, graph.count() as usize, &mut plan)
                .unwrap();
            let Some(Way::Drive(w)) = s.drawn() else {
                panic!("actual retained driving line")
            };
            let first = w.turns().first().expect("actual left junction");
            assert_eq!(first.kind, TurnKind::Left);
            let expected = crate::indicators::signal(w.turns(), s.station(), 0.);
            assert_eq!(s.signal(0.), expected);
            seen_none |= expected.is_none();
            seen_left |= expected == Some(Side::Left);
        }
        assert!(seen_none && seen_left, "35m window not crossed on the actual line");
        // On foot (no Eye walking) the way is dropped: nothing to indicate.
        s.update(1. / 60., Mode::Other, [125., 0.], None, Contact::None, graph.count() as usize, &mut plan)
            .unwrap();
        assert!(s.drawn().is_none() && s.signal(0.).is_none());
    }
}
