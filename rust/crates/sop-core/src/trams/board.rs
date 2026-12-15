//! Source board.ts platform proximity and departures for the admitted service.
//! No timetable/RNG substitution: ETA comes from each actual vehicle's path station.
use super::{Halt, Line, MAX_TRAMS, Service, TramId};
use crate::network::{GraphBudget, GraphMemory, NetworkError, Point};
use std::{mem::size_of, sync::Arc};
struct Spot {
    index: usize,
    route: usize,
    halt: usize,
    front: Point,
    back: Point,
    cell: [i32; 2],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Due {
    pub tram: TramId,
    pub route: usize,
    pub halt: usize,
    pub eta: f64,
    pub here: bool,
    pub mine: bool,
    pub lettered: bool,
    order: usize,
}
/// StopBoard.update samples immediately and restarts its quarter-second
/// countdown on each sample. BusStops.due receives a fixed 0.25 per visit.
#[derive(Default)]
pub struct BoardClock(f64);
impl BoardClock {
    pub const PERIOD: f64 = 0.25;
    pub fn sample(&mut self, dt: f64) -> bool {
        self.0 -= dt;
        if self.0 > 0. { return false; }
        self.0 = Self::PERIOD;
        true
    }
}

pub struct Board {
    lines: Vec<Arc<Line>>,
    spatial: Vec<usize>,
    spots: Vec<Spot>,
    rows: Vec<Due>,
    selected: Option<usize>,
    clock: BoardClock,
    lettered: bool,
    pub mine: f64,
    pub next: f64,
    _memory: GraphMemory,
}
fn away(s: &Spot, p: Point) -> f64 {
    let d = [s.front[0] - s.back[0], s.front[1] - s.back[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let u = if l > 0. {
        ((p[0] - s.back[0]) * d[0] + (p[1] - s.back[1]) * d[1]) / l
    } else {
        0.
    }
    .clamp(0., 1.);
    (s.back[0] + d[0] * u - p[0]).hypot(s.back[1] + d[1] * u - p[1])
}
impl Board {
    pub fn new(line: Arc<Line>, budget: &GraphBudget) -> Result<Self, NetworkError> {
        Self::new_all(vec![line], budget)
    }
    pub fn new_all(lines: Vec<Arc<Line>>, budget: &GraphBudget) -> Result<Self, NetworkError> {
        if lines.is_empty() || lines.len() > 64 {
            return Err(NetworkError::Limit("tram platform route owners"));
        }
        let count = lines.iter().map(|l| l.halts.len()).sum::<usize>();
        if count > 8192 {
            return Err(NetworkError::Limit("tram actual platform count"));
        }
        let memory = budget.reserve_memory(
            size_of::<Self>()
                + lines.capacity() * size_of::<Arc<Line>>()
                + count * (size_of::<Spot>() + size_of::<usize>())
                + MAX_TRAMS * size_of::<Due>()
                + MAX_TRAMS * size_of::<Option<Due>>(),
        )?;
        let mut spots = Vec::with_capacity(count);
        for (route, line) in lines.iter().enumerate() {
            for (i, h) in line.halts.iter().enumerate() {
                let f = line.at(h.station);
                let b = line.at((h.station - 30.).max(0.));
                let front = [f.x, f.y];
                let back = [b.x, b.y];
                spots.push(Spot {
                    index: spots.len(),
                    route,
                    halt: i,
                    front,
                    back,
                    cell: [
                        ((f.x + b.x) / 2. / 50.).floor() as i32,
                        ((f.y + b.y) / 2. / 50.).floor() as i32,
                    ],
                });
            }
        }
        let mut spatial = (0..count).collect::<Vec<_>>();
        spatial.sort_unstable_by_key(|i| (spots[*i].cell, *i));
        Ok(Self {
            lines,
            spatial,
            spots,
            rows: Vec::with_capacity(MAX_TRAMS),
            selected: None,
            clock: BoardClock::default(),
            lettered: false,
            mine: f64::INFINITY,
            next: f64::INFINITY,
            _memory: memory,
        })
    }
    fn near(&self, p: Point, r: f64, mut visit: impl FnMut(&Spot)) {
        let reach = r + 15.;
        for i in ((p[0] - reach) / 50.).floor() as i32..=((p[0] + reach) / 50.).floor() as i32 {
            for j in ((p[1] - reach) / 50.).floor() as i32..=((p[1] + reach) / 50.).floor() as i32 {
                let first = self
                    .spatial
                    .partition_point(|n| self.spots[*n].cell < [i, j]);
                for n in self.spatial[first..]
                    .iter()
                    .take_while(|n| self.spots[**n].cell == [i, j])
                {
                    let s = &self.spots[*n];
                    if away(s, p) < r {
                        visit(s)
                    }
                }
            }
        }
    }
    pub fn update(
        &mut self,
        service: &Service,
        dt: f64,
        p: Point,
        eligible: bool,
    ) -> Result<(), NetworkError> {
        if self.lines.len() != service.lines().len()
            || !self
                .lines
                .iter()
                .zip(service.lines())
                .all(|(a, b)| Arc::ptr_eq(a, b))
            || !p.into_iter().chain([dt]).all(f64::is_finite)
            || !(0. ..=0.25).contains(&dt)
        {
            return Err(NetworkError::Invalid("tram actual board owner/frame"));
        }
        if !self.clock.sample(dt) {
            return Ok(());
        }
        self.lettered = false;
        let mut at = None;
        let mut distance = f64::INFINITY;
        if eligible {
            self.near(p, if self.selected.is_some() { 24. } else { 16. }, |s| {
                let d = away(s, p);
                if d < distance {
                    distance = d;
                    at = Some(s.index)
                }
            })
        }
        self.selected = at;
        self.rows.clear();
        self.mine = f64::INFINITY;
        self.next = f64::INFINITY;
        let Some(at) = at else { return Ok(()) };
        let spot = &self.spots[at];
        let chosen = &self.lines[spot.route].halts[spot.halt];
        let mut undefined = false;
        let mut different = false;
        self.near(spot.front, 150., |s| {
            let h = &self.lines[s.route].halts[s.halt];
            if h.name == chosen.name {
                undefined |= h.platform.is_none();
                different |= h.platform != chosen.platform;
            }
        });
        let lettered = chosen.platform.is_some() && !undefined && different;
        self.lettered = lettered;
        // Source near traversal and vehicle order precede stable ETA sorting. The
        // smallest ETA per actual object gives exactly Source's sort-then-dedup result.
        let mut rows: [Option<Due>; MAX_TRAMS] = [None; MAX_TRAMS];
        let mut order = 0;
        self.near(spot.front, 150., |s| {
            let h = &self.lines[s.route].halts[s.halt];
            if h.name != chosen.name {
                return;
            }
            let mine = if lettered {
                h.platform == chosen.platform
            } else {
                away(s, p) < 25.
            };
            let line = &self.lines[s.route];
            for (n, v) in service.actors().iter().enumerate() {
                if v.line != s.route {
                    continue;
                }
                let here = v.dwell > 0. && v.halt == s.halt;
                let d = line.ahead(service.front(v), h.station);
                if !here && d > line.length - 30. {
                    continue;
                }
                let eta = if here { 0. } else { d / 5.5 };
                if eta >= 1800. {
                    continue;
                }
                let row = Due {
                    tram: v.id,
                    route: s.route,
                    halt: s.halt,
                    eta,
                    here,
                    mine,
                    lettered,
                    order,
                };
                order += 1;
                if rows[n].is_none_or(|old| eta < old.eta) {
                    rows[n] = Some(row)
                }
            }
        });
        self.rows.extend(rows.into_iter().flatten());
        self.rows
            .sort_unstable_by(|a, b| a.eta.total_cmp(&b.eta).then(a.order.cmp(&b.order)));
        self.next = self.rows.first().map_or(f64::INFINITY, |r| r.eta);
        self.mine = self
            .rows
            .iter()
            .find(|r| r.mine)
            .map_or(f64::INFINITY, |r| r.eta);
        Ok(())
    }
    pub fn selected(&self) -> Option<(usize, &Halt)> {
        self.selected.map(|i| {
            let s = &self.spots[i];
            (s.halt, &self.lines[s.route].halts[s.halt])
        })
    }
    /// Platform identity belongs to the stop, even outside the ETA horizon.
    pub fn lettered(&self) -> bool {
        self.lettered
    }
    pub fn selected_route(&self) -> Option<usize> {
        self.selected.map(|i| self.spots[i].route)
    }
    pub fn rows(&self) -> &[Due] {
        &self.rows
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.spots.capacity() * size_of::<Spot>()
            + self.spatial.capacity() * size_of::<usize>()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + self.rows.capacity() * size_of::<Due>()
    }
}
