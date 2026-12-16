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
            // A moving job updates the pin immediately. The in-flight
            // generator keeps its original endpoint until the next replan.
            let goal = if self.walking && continuing_walk {
                self.planned.unwrap_or(goal)
            } else {
                goal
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
