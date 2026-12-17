//! Source busStart/busAt on the actual ordered road receipts. Preparation does
//! not select a line, draw random values or construct any vehicle.
use super::{Line, Run, project};
use crate::network::{
    DriveEdge, DriveGraph, DriveGraphIdentity, GraphMemory, NetworkError, PathPoint,
};
use std::{mem::size_of, sync::Arc};
const LANES: usize = 65_536;
const POINT_WORK: usize = 16_777_216;
struct Lane {
    edge: Arc<DriveEdge>,
    bounds: [f64; 4],
}
struct Group {
    line: Arc<Line>,
    first: usize,
    total: f64,
}
fn inside(bounds: &[f64; 4], p: &[f64; 2]) -> bool {
    p[0] > bounds[0] && p[0] < bounds[2] && p[1] > bounds[1] && p[1] < bounds[3]
}
pub struct Starts {
    owner: DriveGraphIdentity,
    lanes: Vec<Lane>,
    bounds: [f64; 4],
    groups: Vec<Group>,
    _memory: GraphMemory,
}
#[derive(Debug)]
pub struct Start {
    pub line: Arc<Line>,
    pub edge: Arc<DriveEdge>,
    pub station: f64,
    pub along: f64,
}
impl Starts {
    /// Waiting passengers and timetable injections already chose a line.
    pub fn for_stop(g: &DriveGraph, edges: &[Arc<DriveEdge>]) -> Result<Self, NetworkError> {
        Self::prepare(g, &[], edges)
    }
    pub fn prepare(
        g: &DriveGraph,
        lines: &[Arc<Line>],
        edges: &[Arc<DriveEdge>],
    ) -> Result<Self, NetworkError> {
        if edges.len() > LANES
            || lines.len() > 1024
            || edges.iter().any(|e| !g.owns_edge(e))
            || lines.iter().any(|l| !l.budget.same_owner(g.budget()))
        {
            return Err(NetworkError::Invalid("bus source selection owners/bounds"));
        }
        let lane_count = edges
            .iter()
            .filter(|e| !e.raw().bridge && !e.raw().tunnel && e.path().length() >= 16.)
            .count();
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        // Charge actual traversal, including repeated lane occurrences and up to
        // twelve line-local selections. Line vertices already belong to Line.
        let mut work = POINT_WORK;
        let mut spend = |n: usize| -> Result<(), NetworkError> {
            work = work
                .checked_sub(n)
                .ok_or(NetworkError::Limit("bus selection point work"))?;
            Ok(())
        };
        for edge in edges {
            spend(edge.path().pts().len())?;
        }
        let mut longest = 0;
        for line in lines {
            let n = line.path.pts().len();
            spend(n)?;
            longest = longest.max(n);
        }
        spend(12 * longest)?;
        let memory = g.budget().reserve_memory(
            size_of::<Self>() + lane_count * size_of::<Lane>() + lines.len() * size_of::<Group>(),
        )?;
        let mut lanes = Vec::with_capacity(lane_count);
        for e in edges
            .iter()
            .filter(|e| !e.raw().bridge && !e.raw().tunnel && e.path().length() >= 16.)
        {
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in e.path().pts() {
                b[0] = b[0].min(p[0]);
                b[1] = b[1].min(p[1]);
                b[2] = b[2].max(p[0]);
                b[3] = b[3].max(p[1]);
            }
            bounds[0] = bounds[0].min(b[0]);
            bounds[1] = bounds[1].min(b[1]);
            bounds[2] = bounds[2].max(b[2]);
            bounds[3] = bounds[3].max(b[3]);
            lanes.push(Lane {
                edge: e.clone(),
                bounds: b,
            });
        }
        let mut groups = Vec::with_capacity(lines.len());
        for line in lines {
            let mut first = None;
            let mut total = 0.;
            for (i, p) in line.path.pts().iter().enumerate().skip(1) {
                if inside(&bounds, p) {
                    first.get_or_insert(i);
                    total += line.path.cum()[i] - line.path.cum()[i - 1];
                }
            }
            if let Some(first) = first {
                groups.push(Group {
                    line: line.clone(),
                    first,
                    total,
                });
            }
        }
        Ok(Self {
            owner: g.identity(),
            lanes,
            bounds,
            groups,
            _memory: memory,
        })
    }
    fn lane_at(&self, p: PathPoint) -> Option<(Arc<DriveEdge>, f64)> {
        let mut best = None;
        let mut distance = 8.;
        for Lane { edge, bounds: b } in &self.lanes {
            if p.x < b[0] - distance
                || p.x > b[2] + distance
                || p.y < b[1] - distance
                || p.y > b[3] + distance
            {
                continue;
            }
            let hit = project(edge.path(), p.x, p.y, 0., edge.path().length());
            if hit.d >= distance || hit.s < 6. || hit.s > edge.path().length() - 8. {
                continue;
            }
            if (edge.path().at(hit.s).ang - p.ang).cos() < 0.8 {
                continue;
            }
            best = Some((edge.clone(), hit.s));
            distance = hit.d;
        }
        best
    }
    pub fn at(
        &self,
        g: &DriveGraph,
        line: Arc<Line>,
        along: f64,
        max: f64,
        ok: &mut impl FnMut(f64, f64) -> bool,
    ) -> Result<Option<Start>, NetworkError> {
        self.at_admitted(g,line,along,max,ok,&mut |_,_|true)
    }
    /// Run the host's physical admission on the projected lane, separate
    /// from Source's visibility and spacing tests at the route position.
    pub fn at_admitted(
        &self,
        g: &DriveGraph,
        line: Arc<Line>,
        along: f64,
        max: f64,
        ok: &mut impl FnMut(f64, f64) -> bool,
        admit: &mut impl FnMut(&Line,[f64;2])->bool,
    ) -> Result<Option<Start>, NetworkError> {
        if !g.owns_identity(&self.owner)
            || !line.budget.same_owner(g.budget())
            || !along.is_finite()
            || max.is_nan()
        {
            return Err(NetworkError::Invalid("busAt actual owners/position"));
        }
        let mut at = along;
        let end = max.min(along + 150.).min(line.path.length() - 50.);
        while at < end {
            let p = line.path.at(at);
            if ok(p.x, p.y)
                && let Some((edge, station)) = self.lane_at(p)
            {
                let lane = edge.path().at(station);
                if ok(lane.x, lane.y) && admit(&line,[lane.x,lane.y]) {
                    return Ok(Some(Start {
                        line,
                        edge,
                        station,
                        along: at,
                    }));
                }
            }
            at += 15.;
        }
        Ok(None)
    }
    pub fn random(
        &self,
        g: &DriveGraph,
        random: &mut dyn FnMut() -> f64,
        ok: &mut impl FnMut(f64, f64) -> bool,
        running: &mut impl FnMut(&Line, f64) -> bool,
    ) -> Result<Option<Start>, NetworkError> {
        self.random_admitted(g,random,ok,running,&mut 12,&mut |_,_|true)
    }
    /// Run the host's physical admission on the projected lane, separate
    /// from Source's visibility and spacing tests at the route position.
    pub fn random_admitted(
        &self,
        g: &DriveGraph,
        random: &mut dyn FnMut() -> f64,
        ok: &mut impl FnMut(f64, f64) -> bool,
        running: &mut impl FnMut(&Line, f64) -> bool,
        remaining: &mut u8,
        admit: &mut impl FnMut(&Line,[f64;2])->bool,
    ) -> Result<Option<Start>, NetworkError> {
        if !g.owns_identity(&self.owner) {
            return Err(NetworkError::Invalid("busStart actual graph"));
        }
        if self.groups.is_empty() {
            return Ok(None);
        }
        if *remaining>12 {return Err(NetworkError::Invalid("busStart attempt budget"))}
        while *remaining>0 {
            *remaining-=1;
            let group = &self.groups[(sample(random)? * self.groups.len() as f64).floor() as usize];
            let mut pick = sample(random)? * group.total;
            // Repeat Source's ordered subtraction, including the first-span
            // fallback on a rounded total. No cumulative search or extra draws.
            let line = &group.line;
            let cum = line.path.cum();
            let mut end = group.first;
            for (i, p) in line.path.pts().iter().enumerate().skip(group.first) {
                if inside(&self.bounds, p) {
                    pick -= cum[i] - cum[i - 1];
                    if pick < 0. {
                        end = i;
                        break;
                    }
                }
            }
            let along = cum[end - 1] + sample(random)? * (cum[end] - cum[end - 1]);
            if running(line, along) {
                continue;
            }
            let p = line.path.at(along);
            if !ok(p.x, p.y) {
                continue;
            }
            if let Some((edge, station)) = self.lane_at(p) {
                let lane=edge.path().at(station);
                if !admit(line,[lane.x,lane.y]){continue}
                return Ok(Some(Start {
                    line: line.clone(),
                    edge,
                    station,
                    along,
                }));
            }
        }
        Ok(None)
    }
}
fn sample(r: &mut dyn FnMut() -> f64) -> Result<f64, NetworkError> {
    let v = r();
    if (0. ..1.).contains(&v) {
        Ok(v)
    } else {
        Err(NetworkError::Invalid("bus source random"))
    }
}
impl Start {
    pub fn prepare_run(&self, g: &DriveGraph) -> Result<Run, NetworkError> {
        if !g.owns_edge(&self.edge)
            || !self.station.is_finite()
            || !(6. ..=self.edge.path().length() - 8.).contains(&self.station)
        {
            return Err(NetworkError::Invalid("bus selected actual lane"));
        }
        Run::new(self.line.clone(), self.along, g.budget())
    }
}
