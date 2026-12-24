//! Source buses.ts route policy. Traffic remains the one road-body mover;
//! these values never advance a car, allocate a City ID or alter the Clock.
use crate::network::{
    DriveEdge, DriveGraph, GraphBudget, GraphMemory, NetworkError, Polyline,
};
use std::{collections::VecDeque, mem::size_of, sync::Arc};
/// buses.ts project differs from assist.ts. Window endpoints include
/// intersecting segments in full and an empty window returns its start.
pub struct Projection {
    pub s: f64,
    pub d: f64,
}
pub fn project(path: &Polyline, x: f64, y: f64, from: f64, to: f64) -> Projection {
    path.window(from, to).bus_projection(x, y)
}
impl crate::network::Window<'_> {
    fn bus_projection(self, x: f64, y: f64) -> Projection {
        let cum = self.path.cum();
        let mut best = Projection { s: self.from, d: f64::INFINITY };
        for i in self.segments {
            let p = &self.path.pts()[i..=i+1];
            let [ax, ay] = p[0];
            let dx = p[1][0] - ax;
            let dy = p[1][1] - ay;
            let len2 = dx*dx + dy*dy;
            let len2 = if len2 == 0. { 1. } else { len2 };
            let t = (((x-ax)*dx + (y-ay)*dy) / len2).clamp(0., 1.);
            let d = crate::interaction::distance(x - (ax + dx*t), y - (ay + dy*t));
            if d < best.d {
                best = Projection { s: cum[i] + t*len2.sqrt(), d };
            }
        }
        best
    }
}
#[test]
fn bus_projection_preserves_windows_and_first_ties() {
    let p = Polyline::new(vec![[0.,0.],[10.,0.],[0.,0.]]).unwrap();
    let first = project(&p, 2., 3., 10., 10.);
    assert_eq!((first.s, first.d), (2., 3.));
    assert_eq!(project(&p, 2., 3., 11., 13.).s, 18.);
    let empty = project(&p, 2., 3., 21., 24.);
    assert_eq!((empty.s, empty.d), (21., f64::INFINITY));
}

mod detour;
mod ride;
mod start;
pub use detour::Detour;
pub use ride::{Exit, Ride, Seat, Takeover};
pub use start::{Start, Starts};
/// main.ts lifeSpots tests player distance independently of the camera.
/// TileWorld.grid.at returns 255 for an unloaded tile, but a positive
/// street level can make a blocked base cell passable. This is a spawn
/// query only. The constructor still requires the actual support footprint.
pub fn life_spot(
    world: &impl crate::play::Ground,
    player: [f64; 2],
    point: [f64; 2],
    minimum: f64,
) -> bool {
    let d = (point[0] - player[0]).hypot(point[1] - player[1]);
    d > minimum && d < crate::crowd::population::LIFE_RADIUS
        && crate::support::untracked_cell(world, point[0], point[1]).is_some_and(|cell| cell != 255)
}

#[test]
fn bus_life_spots_use_open_player_radii_and_actual_grid_levels() {
    struct Street(bool, i32);
    impl crate::play::Ground for Street {
        fn ready(&self, _: f64, _: f64) -> bool { self.0 }
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { true }
        fn each_level(&self, _: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) { visit(self.1, 6.) }
    }
    let test = |w: Street, d: f64, min: f64| life_spot(&w, [-80., 16.], [-80., 16. + d], min);
    for min in [25., 40.] {
        for d in [min, min + 0.01, 329.999, 330., 380.] {
            assert_eq!(test(Street(true, 1), d, min), d > min && d < 330.);
        }
        assert!(!test(Street(false, 1), 75., min));
        assert!(!test(Street(true, -1), 75., min));
        assert!(!test(Street(true, crate::support::ROOFTOP), 75., min));
    }
}
pub const PLAN_CAP: usize = 4096;
const OFF: f64 = 12.;
#[derive(Clone, Debug)]
pub struct Halt {
    pub along: f64,
    pub name: String,
    pub platform: Option<String>,
}
pub struct Line {
    pub reference: String,
    pub destination: String,
    pub path: Polyline,
    pub stops: Vec<Halt>,
    // (arrival, departure) seconds from service midnight. Empty on ambient lines.
    calls: Vec<[f64; 2]>,
    budget: GraphBudget,
    storage: LineStorage,
}
enum LineStorage{Graph(GraphMemory),Source{credit:crate::cpu_lease::CpuLease,sha:[u8;32]}}
#[derive(Debug)]
pub struct Run {
    pub line: Arc<Line>,
    pub along: f64,
    pub ahead: f64,
    pub stop: usize,
    pub dwell: f64,
    pub lost: bool,
    pub back: f64,
    pub away: bool,
    relative: Option<f64>,
    plan: VecDeque<Arc<DriveEdge>>,
    _memory: GraphMemory,
}
#[derive(Clone, Copy, Debug)]
pub struct StopControl {
    pub target: Option<f64>,
    pub doors: Option<bool>,
}
impl Run {
    pub fn new(line: Arc<Line>, along: f64, budget: &GraphBudget) -> Result<Self, NetworkError> {
        if !along.is_finite() || !line.budget.same_owner(budget) {
            return Err(NetworkError::Invalid("bus source station"));
        }
        let memory =
            budget.reserve_memory(size_of::<Self>() + PLAN_CAP * size_of::<Arc<DriveEdge>>())?;
        let stop = line
            .stops
            .iter()
            .position(|s| s.along > along + 8.)
            .unwrap_or(line.stops.len());
        Ok(Self {
            line,
            along,
            ahead: along,
            stop,
            dwell: 0.,
            lost: false,
            back: 0.,
            away: false,
            relative: None,
            plan: VecDeque::with_capacity(PLAN_CAP),
            _memory: memory,
        })
    }
    pub(crate) fn reset_policy(&mut self, line: Arc<Line>, along: f64) -> Result<(), NetworkError> {
        if !along.is_finite() || !self.line.budget.same_owner(&line.budget) {
            return Err(NetworkError::Invalid("bus source policy work reset"));
        }
        self.relative = None;
        self.line = line;
        self.along = along;
        self.ahead = along;
        self.stop = self
            .line
            .stops
            .iter()
            .position(|s| s.along > along + 8.)
            .unwrap_or(self.line.stops.len());
        self.dwell = 0.;
        self.lost = false;
        self.back = 0.;
        self.away = false;
        self.plan.clear();
        Ok(())
    }
    pub(crate) fn copy_policy_from(&mut self, source: &Self) -> Result<(), NetworkError> {
        if !self.line.budget.same_owner(&source.line.budget)
            || self.plan.capacity() < source.plan.len()
        {
            return Err(NetworkError::Invalid("bus policy work owner/capacity"));
        }
        self.relative = source.relative;
        self.line = source.line.clone();
        self.along = source.along;
        self.ahead = source.ahead;
        self.stop = source.stop;
        self.dwell = source.dwell;
        self.lost = source.lost;
        self.back = source.back;
        self.away = source.away;
        self.plan.clear();
        self.plan.extend(source.plan.iter().cloned());
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.plan.capacity() * size_of::<Arc<DriveEdge>>()
    }
    /// Called before traffic preflight, using the existing city clock. On a
    /// time seek the original run keeps its route but stops following time.
    pub fn follow(&mut self, relative: Option<f64>) -> Result<(), NetworkError> {
        if relative.is_some_and(|t| !t.is_finite() || self.line.calls.is_empty()) {
            return Err(NetworkError::Invalid("bus schedule clock"));
        }
        self.relative = relative;
        Ok(())
    }
    pub fn track(&mut self, x: f64, y: f64) -> Result<(), NetworkError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(NetworkError::Invalid("bus real position"));
        }
        let mut hit = project(&self.line.path, x, y, self.along - 5., self.along + 40.);
        if hit.d >= OFF && self.back != 0. {
            hit = project(&self.line.path, x, y, self.back - 80., self.back + 40.);
        }
        if hit.d >= OFF {
            self.away = self.away || self.back != 0.;
            return Ok(());
        }
        if hit.s <= self.along {
            return Ok(());
        }
        self.along = hit.s;
        if self.away {
            while self.stop < self.line.stops.len() && self.line.stops[self.stop].along < hit.s + 8.
            {
                self.stop += 1;
            }
        }
        self.away = false;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn off(
        &self,
        g: &DriveGraph,
        f: &DriveEdge,
        need: f64,
        most: f64,
        depth: usize,
        before: f64,
        work: &mut usize,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<f64, NetworkError> {
        let len = f.path().length();
        let left = self.line.path.length() - self.ahead - before - 5.;
        let mut worst = 0f64;
        let samples = if depth > 0 {
            [8f64.min(len), need.min(len), f64::NAN]
        } else {
            [8f64.min(len), 25f64.min(len), len.min(8f64.max(left))]
        };
        for at in samples.into_iter().filter(|x| x.is_finite()) {
            let span = self.line.path.window(self.ahead - 15., self.ahead + before + len + 60.);
            *work = work.checked_add(span.cost())
                .filter(|n| *n <= 2_000_000)
                .ok_or(NetworkError::Limit("bus junction work"))?;
            let p = f.path().at(at);
            worst = worst.max(span.bus_projection(p.x, p.y).d);
            if worst >= most {
                return Ok(worst);
            }
        }
        if len >= need || depth >= 3 || left < len + 10. {
            return Ok(worst);
        }
        let mut best = f64::INFINITY;
        let mut any = false;
        ready(f)?;
        for next in g.outgoing(&f.raw().v) {
            if Some(next.serial()) != f.twin() {
                any = true;
                best = best.min(self.off(
                    g,
                    next,
                    need - len,
                    most,
                    depth + 1,
                    before + len,
                    work,
                    ready,
                )?);
            }
        }
        Ok(if !any { worst } else { worst.max(best) })
    }
    pub fn pick(
        &mut self,
        g: &DriveGraph,
        e: &Arc<DriveEdge>,
        options: &[Arc<DriveEdge>],
        work: &mut Detour,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        self.pick_ready(g, e, options, work, &mut |_| Ok(()))
    }
    pub(crate) fn pick_ready(
        &mut self,
        g: &DriveGraph,
        e: &Arc<DriveEdge>,
        options: &[Arc<DriveEdge>],
        work: &mut Detour,
        ready: &mut dyn FnMut(&DriveEdge) -> Result<(), NetworkError>,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        ready(e)?;
        if !self.line.budget.same_owner(g.budget())
            || !g.owns_edge(e)
            || options.iter().any(|f| !g.owns_edge(f))
        {
            return Err(NetworkError::Invalid("bus owned junction"));
        }
        if self.lost || options.is_empty() {
            return Ok(None);
        }
        if let Some(f) = self.plan.pop_front() {
            if options.iter().any(|o| Arc::ptr_eq(o, &f)) {
                if self.plan.is_empty() {
                    self.ahead = self.back;
                }
                return Ok(Some(f));
            }
            self.plan.clear();
        }
        let end = e.path().at(e.path().length());
        self.ahead = self.ahead.max(
            project(
                &self.line.path,
                end.x,
                end.y,
                self.ahead - 15.,
                self.ahead + e.path().length() + 60.,
            )
            .s,
        );
        let mut best = None;
        let mut best_d = OFF;
        let mut work_count = 0;
        for f in options {
            let d = self.off(g, f, 25., best_d, 0, 0., &mut work_count, ready)?;
            if d < best_d {
                best_d = d;
                best = Some(f.clone());
            }
        }
        if self.ahead > self.line.path.length() - 10. {
            self.lost = true;
        } else if best.is_none() {
            best = work.find(
                g,
                e,
                &self.line.path,
                self.ahead,
                &mut self.plan,
                &mut self.back,
                ready,
            )?;
            if self.plan.is_empty() && best.is_some() {
                self.ahead = self.back;
            }
        }
        if best.is_none() {
            self.lost = true;
        }
        Ok(if self.lost { None } else { best })
    }
    /// Called at the real Source Traffic stop branch, before signals and the
    /// existing speed/movement pass. No second mover or timer is introduced.
    pub fn stop_control(
        &mut self,
        x: f64,
        y: f64,
        length: f64,
        speed: f64,
        dt: f64,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<StopControl, NetworkError> {
        if ![length, speed, dt].into_iter().all(f64::is_finite)
            || length <= 0.
            || !(0. ..=1. / 60. + 1e-12).contains(&dt)
        {
            return Err(NetworkError::Invalid("bus source stop inputs"));
        }
        if self.lost {
            return Ok(StopControl {
                target: None,
                doors: None,
            });
        }
        self.track(x, y)?;
        // Track can advance the stop when rejoining after a detour.
        let timing = self.relative.zip(self.line.calls.get(self.stop));
        if self.dwell > 0. {
            let early = timing.is_some_and(|(t, times)| t < times[1]);
            self.dwell -= dt;
            if early {
                self.dwell = self.dwell.max(1.);
            }
            let doors = self.dwell > 1.6 || early;
            if self.dwell <= 0. {
                self.stop += 1;
            }
            return Ok(StopControl {
                target: Some(0.),
                doors: Some(doors),
            });
        }
        if let Some(stop) = self.line.stops.get(self.stop)
            && !self.away
        {
            let left = stop.along - self.along - length / 2. + 1.;
            if left < -4. {
                self.stop += 1;
            } else if left < 1. && speed < 0.6 {
                let r = random();
                if !(0. ..1.).contains(&r) {
                    return Err(NetworkError::Invalid("bus shared random"));
                }
                self.dwell = 10. + r * 5.;
            } else {
                let mut target = (2. * 1.1 * left.max(0.)).sqrt() + 0.3;
                if let Some((t, times)) = timing {
                    let remaining = times[0] - t;
                    if remaining > 0. && left > 1. {
                        target = target.min((left / remaining).max(0.6));
                    }
                }
                return Ok(StopControl {
                    target: Some(target),
                    doors: None,
                });
            }
        }
        Ok(StopControl {
            target: None,
            doors: None,
        })
    }
}
impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BusLine")
            .field("reference", &self.reference)
            .field("destination", &self.destination)
            .field("stops", &self.stops.len())
            .finish_non_exhaustive()
    }
}
impl Line {
    pub fn prepare(
        reference: String,
        destination: String,
        path: Polyline,
        stops: Vec<Halt>,
        budget: &GraphBudget,
    ) -> Result<Arc<Self>, NetworkError> {
        Self::prepare_timed(reference, destination, path, stops, Vec::new(), budget)
    }
    pub fn prepare_timed(
        reference: String,
        destination: String,
        path: Polyline,
        stops: Vec<Halt>,
        calls: Vec<[f64; 2]>,
        budget: &GraphBudget,
    ) -> Result<Arc<Self>, NetworkError> {
        let bytes = Self::timed_storage_bytes(&reference, &destination, &path, &stops, &calls)?;
        let memory = budget.reserve_memory(bytes)?;
        Ok(Arc::new(Self { reference, destination, path, stops, calls,
            budget: budget.clone(), storage: LineStorage::Graph(memory) }))
    }
    pub fn timed_storage_bytes(reference: &String, destination: &String, path: &Polyline,
        stops: &Vec<Halt>, calls: &Vec<[f64; 2]>) -> Result<usize, NetworkError> {
        if !calls.is_empty() && (calls.len() != stops.len()
            || calls.iter().any(|[a, d]| !a.is_finite() || !d.is_finite() || a > d)
            || calls.windows(2).any(|w| w[0][1] > w[1][0]))
        {
            return Err(NetworkError::Invalid("bus schedule calls"));
        }
        Self::storage_bytes(reference, destination, path, stops)?
            .checked_add(calls.capacity() * size_of::<[f64; 2]>())
            .ok_or(NetworkError::Limit("bus schedule storage"))
    }

    /// World authenticates its map/feed and splits an exclusive SAME-Cache
    /// lease before calling. Every Arc/Run retains this actual non-Clone debit;
    /// a unit Arc or uncharged claimed byte count cannot fund a Source Line.
    pub fn prepare_source(reference:String,destination:String,path:Polyline,stops:Vec<Halt>,budget:&GraphBudget,credit:crate::cpu_lease::CpuLease,sha:[u8;32])->Result<Arc<Self>,NetworkError>{
        Self::prepare_source_timed(reference,destination,path,stops,Vec::new(),budget,credit,sha)
    }
    #[allow(clippy::too_many_arguments, reason="Source route, timed calls and exclusive cache credit")]
    pub fn prepare_source_timed(reference:String,destination:String,path:Polyline,stops:Vec<Halt>,
        calls:Vec<[f64;2]>,budget:&GraphBudget,credit:crate::cpu_lease::CpuLease,sha:[u8;32])->Result<Arc<Self>,NetworkError>{
        let bytes=Self::timed_storage_bytes(&reference,&destination,&path,&stops,&calls)?;
        if credit.bytes()!=bytes{return Err(NetworkError::Limit("Source Line exact owned CPU credit"));}
        Ok(Arc::new(Self{reference,destination,path,stops,calls,budget:budget.clone(),storage:LineStorage::Source{credit,sha}}))
    }
    /// Actual capacities are needed: these inputs are already constructed under
    /// the authenticated cold phase and must remain paid before Arc escape.
    pub fn storage_bytes(reference:&String,destination:&String,path:&Polyline,stops:&Vec<Halt>)->Result<usize,NetworkError>{
        if reference.len() > 4096
            || destination.len() > 4096
            || stops.len() > 8192
            || stops.iter().any(|h| {
                !h.along.is_finite()
                    || h.name.len() > 4096
                    || h.platform.as_ref().is_some_and(|p| p.len() > 4096)
            })
        {
            return Err(NetworkError::Invalid("actual bus line metadata"));
        }
        let overflow=NetworkError::Limit("bus line storage bytes");
        let path_bytes=path.retained_bytes().checked_sub(size_of::<Polyline>()).ok_or(overflow)?;
        let stop_bytes=stops.capacity().checked_mul(size_of::<Halt>()).ok_or(overflow)?;
        let base=[size_of::<Self>(),2*size_of::<usize>(),reference.capacity(),destination.capacity(),path_bytes,stop_bytes]
            .into_iter().try_fold(0usize,|n,bytes|n.checked_add(bytes).ok_or(overflow))?;
        stops.iter().try_fold(base,|n,h|n.checked_add(h.name.capacity()).and_then(|n|n.checked_add(h.platform.as_ref().map_or(0,String::capacity))).ok_or(overflow))
    }
    pub fn storage_charge(&self)->usize{match &self.storage{LineStorage::Graph(m)=>m.bytes(),LineStorage::Source{credit,..}=>credit.bytes()}}
    pub fn source_sha(&self)->Option<[u8;32]>{match self.storage{LineStorage::Graph(_)=>None,LineStorage::Source{sha,..}=>Some(sha)}}
    pub fn source_credit_matches(&self,owner:&crate::cpu_lease::CpuLease,source:[u8;32])->bool{
        matches!(&self.storage,LineStorage::Source{credit,sha}if *sha==source&&credit.same_ledger(owner))
    }
    pub fn small(&self) -> bool {
        matches!(self.reference.as_str(), "194" | "207")
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.reference.capacity()
            + self.destination.capacity()
            + self.path.retained_bytes()
            - size_of::<Polyline>()
            + self.calls.capacity() * size_of::<[f64; 2]>()
            + self.stops.capacity() * size_of::<Halt>()
            + self
                .stops
                .iter()
                .map(|h| h.name.capacity() + h.platform.as_ref().map_or(0, String::capacity))
                .sum::<usize>()
    }
}

#[cfg(test)]
mod timed_tests {
    use super::*;
    use crate::network::GraphLimits;

    #[test]
    fn timetable_controls_speed_and_doors_without_extra_draws() {
        let budget = GraphBudget::new(GraphLimits::default());
        let line = Line::prepare_timed(
            "227".into(), "Háje".into(),
            Polyline::new(vec![[0., 0.], [250., 0.]]).unwrap(),
            vec![Halt { along: 105., name: "Test".into(), platform: Some("S".into()) }],
            vec![[100., 120.]], &budget,
        ).unwrap();
        assert_eq!(line.retained_bytes(), line.storage_charge());
        let mut run = Run::new(line.clone(), 70., &budget).unwrap();
        let dt = 1. / 60.;
        let mut draws = 0;
        let mut random = || { draws += 1; 0.5 };
        run.follow(Some(0.)).unwrap();
        assert_eq!(run.stop_control(70., 0., 12., 3., dt, &mut random).unwrap().target, Some(0.6));
        run.follow(Some(90.)).unwrap();
        assert_eq!(run.stop_control(70., 0., 12., 3., dt, &mut random).unwrap().target, Some(3.));
        let mut probe = Run::new(line.clone(), 60., &budget).unwrap();
        probe.copy_policy_from(&run).unwrap();
        assert_eq!(probe.stop_control(70., 0., 12., 3., dt, &mut random).unwrap().target, Some(3.));
        probe.reset_policy(line, 70.).unwrap();
        assert!(probe.stop_control(70., 0., 12., 3., dt, &mut random).unwrap().target.unwrap() > 8.);
        run.stop_control(100., 0., 12., 0., dt, &mut random).unwrap();
        assert_eq!(run.dwell, 12.5);
        for i in 0..1800 {
            run.follow(Some(90. + i as f64 * dt)).unwrap();
            let c = run.stop_control(100., 0., 12., 0., dt, &mut random).unwrap();
            assert_eq!((c.doors, c.target, run.stop), (Some(true), Some(0.), 0));
        }
        assert_eq!(run.dwell, 1.);
        run.follow(Some(120.)).unwrap();
        for _ in 0..60 {
            assert_eq!(run.stop_control(100., 0., 12., 0., dt, &mut random).unwrap().doors, Some(false));
        }
        assert_eq!(run.stop, 1);
        assert_eq!(draws, 1);
        assert!(run.follow(Some(f64::NAN)).is_err());
    }
}
