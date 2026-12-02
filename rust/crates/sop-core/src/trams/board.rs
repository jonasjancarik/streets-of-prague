//! Source board.ts platform proximity and departures for the admitted service.
//! No timetable/RNG substitution: ETA comes from each actual vehicle's path station.
use super::{Halt, Line, MAX_TRAMS, Service, TramId};
use crate::network::{GraphBudget, GraphMemory, NetworkError, Point};
use std::{mem::size_of, sync::Arc};
struct Spot {
    halt: usize,
    front: Point,
    back: Point,
    cell: [i32; 2],
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Due {
    pub tram: TramId,
    pub halt: usize,
    pub eta: f64,
    pub here: bool,
    pub mine: bool,
    pub lettered: bool,
    order: usize,
}
pub struct Board {
    line: Arc<Line>,
    spots: Vec<Spot>,
    rows: Vec<Due>,
    selected: Option<usize>,
    left: f64,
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
        let memory = budget.reserve_memory(
            size_of::<Self>() + line.halts.len() * size_of::<Spot>() + MAX_TRAMS * size_of::<Due>(),
        )?;
        let mut spots = Vec::with_capacity(line.halts.len());
        for (i, h) in line.halts.iter().enumerate() {
            let f = line.at(h.station);
            let b = line.at((h.station - 30.).max(0.));
            let front = [f.x, f.y];
            let back = [b.x, b.y];
            spots.push(Spot {
                halt: i,
                front,
                back,
                cell: [
                    ((f.x + b.x) / 2. / 50.).floor() as i32,
                    ((f.y + b.y) / 2. / 50.).floor() as i32,
                ],
            });
        }
        Ok(Self {
            line,
            spots,
            rows: Vec::with_capacity(MAX_TRAMS),
            selected: None,
            left: 0.,
            mine: f64::INFINITY,
            next: f64::INFINITY,
            _memory: memory,
        })
    }
    fn near(&self, p: Point, r: f64, mut visit: impl FnMut(&Spot)) {
        let reach = r + 15.;
        for i in ((p[0] - reach) / 50.).floor() as i32..=((p[0] + reach) / 50.).floor() as i32 {
            for j in ((p[1] - reach) / 50.).floor() as i32..=((p[1] + reach) / 50.).floor() as i32 {
                for s in &self.spots {
                    if s.cell == [i, j] && away(s, p) < r {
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
        if !Arc::ptr_eq(&self.line, &service.line)
            || !p.into_iter().chain([dt]).all(f64::is_finite)
            || !(0. ..=0.25).contains(&dt)
        {
            return Err(NetworkError::Invalid("tram actual board owner/frame"));
        }
        self.left -= dt;
        if self.left > 0. {
            return Ok(());
        }
        self.left = 0.25;
        let mut at = None;
        let mut distance = f64::INFINITY;
        if eligible {
            self.near(p, if self.selected.is_some() { 24. } else { 16. }, |s| {
                let d = away(s, p);
                if d < distance {
                    distance = d;
                    at = Some(s.halt)
                }
            })
        }
        self.selected = at;
        self.rows.clear();
        self.mine = f64::INFINITY;
        self.next = f64::INFINITY;
        let Some(at) = at else { return Ok(()) };
        let spot = &self.spots[at];
        let chosen = &self.line.halts[at];
        let mut undefined = false;
        let mut different = false;
        self.near(spot.front, 150., |s| {
            let h = &self.line.halts[s.halt];
            if h.name == chosen.name {
                undefined |= h.platform.is_none();
                different |= h.platform != chosen.platform;
            }
        });
        let lettered = chosen.platform.is_some() && !undefined && different;
        // Source near traversal and vehicle order precede stable ETA sorting. The
        // smallest ETA per actual object gives exactly Source's sort-then-dedup result.
        let mut rows: [Option<Due>; MAX_TRAMS] = [None; MAX_TRAMS];
        let mut order = 0;
        self.near(spot.front, 150., |s| {
            let h = &self.line.halts[s.halt];
            if h.name != chosen.name {
                return;
            }
            let mine = if lettered {
                h.platform == chosen.platform
            } else {
                away(s, p) < 25.
            };
            for (n, v) in service.actors().iter().enumerate() {
                let here = v.dwell > 0. && v.halt == s.halt;
                let d = self.line.ahead(service.front(v), h.station);
                if !here && d > self.line.length - 30. {
                    continue;
                }
                let eta = if here { 0. } else { d / 5.5 };
                if eta >= 1800. {
                    continue;
                }
                let row = Due {
                    tram: v.id,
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
        self.selected.map(|i| (i, &self.line.halts[i]))
    }
    pub fn rows(&self) -> &[Due] {
        &self.rows
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.spots.capacity() * size_of::<Spot>()
            + self.rows.capacity() * size_of::<Due>()
    }
}
