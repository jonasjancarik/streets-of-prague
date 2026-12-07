//! Source buses.ts route policy. Traffic remains the one road-body mover;
//! these values never advance a car, allocate a City ID or alter the Clock.
use crate::network::{
    DriveEdge, DriveGraph, GraphBudget, GraphMemory, NetworkError, Polyline, project,
};
use std::{collections::VecDeque, mem::size_of, sync::Arc};
mod detour;
mod ride;
mod start;
pub use detour::Detour;
pub use ride::{Exit, Ride, Seat, Takeover};
pub use start::{Start, Starts};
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
            plan: VecDeque::with_capacity(PLAN_CAP),
            _memory: memory,
        })
    }
    pub(crate) fn reset_policy(&mut self, line: Arc<Line>, along: f64) -> Result<(), NetworkError> {
        if !along.is_finite() || !self.line.budget.same_owner(&line.budget) {
            return Err(NetworkError::Invalid("bus source policy work reset"));
        }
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
            *work = work
                .checked_add(self.line.path.pts().len())
                .filter(|n| *n <= 2_000_000)
                .ok_or(NetworkError::Limit("bus junction work"))?;
            let p = f.path().at(at);
            worst = worst.max(
                project(
                    &self.line.path,
                    p.x,
                    p.y,
                    self.ahead - 15.,
                    self.ahead + before + len + 60.,
                )
                .d,
            );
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
        e: &DriveEdge,
        options: &[Arc<DriveEdge>],
        work: &mut Detour,
    ) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
        self.pick_ready(g, e, options, work, &mut |_| Ok(()))
    }
    pub(crate) fn pick_ready(
        &mut self,
        g: &DriveGraph,
        e: &DriveEdge,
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
        if self.dwell > 0. {
            self.dwell -= dt;
            let doors = self.dwell > 1.6;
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
                return Ok(StopControl {
                    target: Some((2. * 1.1 * left.max(0.)).sqrt() + 0.3),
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
        let bytes=Self::storage_bytes(&reference,&destination,&path,&stops)?;
        let memory=budget.reserve_memory(bytes)?;
        Ok(Arc::new(Self{reference,destination,path,stops,budget:budget.clone(),storage:LineStorage::Graph(memory)}))
    }
    /// World authenticates its map/feed and splits an exclusive SAME-Cache
    /// lease before calling. Every Arc/Run retains this actual non-Clone debit;
    /// a unit Arc or uncharged claimed byte count cannot fund a Source Line.
    pub fn prepare_source(reference:String,destination:String,path:Polyline,stops:Vec<Halt>,budget:&GraphBudget,credit:crate::cpu_lease::CpuLease,sha:[u8;32])->Result<Arc<Self>,NetworkError>{
        let bytes=Self::storage_bytes(&reference,&destination,&path,&stops)?;
        if credit.bytes()!=bytes{return Err(NetworkError::Limit("Source Line exact owned CPU credit"));}
        Ok(Arc::new(Self{reference,destination,path,stops,budget:budget.clone(),storage:LineStorage::Source{credit,sha}}))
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
            + self.stops.capacity() * size_of::<Halt>()
            + self
                .stops
                .iter()
                .map(|h| h.name.capacity() + h.platform.as_ref().map_or(0, String::capacity))
                .sum::<usize>()
    }
}
