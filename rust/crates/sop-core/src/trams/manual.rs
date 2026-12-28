//! Actual tracks.ts/tramdrive.ts. The open track belongs to the same Source
//! actor; the later Service::update remains its sole placement phase.
use super::{HALF, Line, Part};
use crate::network::{GraphBudget, GraphMemory, NetworkError, Point};
use std::{collections::HashMap, mem::size_of, sync::Arc};
type Result<T> = std::result::Result<T, NetworkError>;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct OptionTurn {
    pub turn: i8,
    pub node: usize,
}
pub struct TrackNet {
    pub xy: Vec<Point>,
    pub outs: Vec<Vec<usize>>,
    ids: HashMap<[u64; 2], usize>,
    _memory: GraphMemory,
}
fn key(p: Point) -> [u64; 2] {
    p.map(|v| if v == 0. { 0 } else { v.to_bits() })
}
impl TrackNet {
    pub fn new(lines: &[Arc<Line>], budget: &GraphBudget) -> Result<Self> {
        let points = lines.iter().map(|l| l.points.len()).sum::<usize>();
        let staging = budget.reserve_memory(size_of::<Self>() + points * 192)?;
        let mut xy = Vec::new();
        let mut outs: Vec<Vec<usize>> = Vec::new();
        let mut ids = HashMap::new();
        for line in lines {
            let mut previous: Option<usize> = None;
            for &p in &line.points {
                let n = *ids.entry(key(p)).or_insert_with(|| {
                    let n = xy.len();
                    xy.push(p);
                    outs.push(Vec::new());
                    n
                });
                if let Some(prev) = previous
                    && prev != n
                    && !outs[prev].contains(&n)
                {
                    outs[prev].push(n);
                }
                previous = Some(n);
            }
        }
        let bytes = size_of::<Self>()
            + xy.capacity() * size_of::<Point>()
            + outs.capacity() * size_of::<Vec<usize>>()
            + outs
                .iter()
                .map(|r| r.capacity() * size_of::<usize>())
                .sum::<usize>()
            + ids.capacity() * 96;
        let memory = budget.reserve_memory(bytes)?;
        drop(staging);
        Ok(Self {
            xy,
            outs,
            ids,
            _memory: memory,
        })
    }
    pub fn node(&self, p: Point) -> Result<usize> {
        self.ids
            .get(&key(p))
            .copied()
            .ok_or(NetworkError::Invalid("actual tram track point"))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.xy.capacity() * 16
            + self.outs.capacity() * size_of::<Vec<usize>>()
            + self
                .outs
                .iter()
                .map(|v| v.capacity() * size_of::<usize>())
                .sum::<usize>()
            + self.ids.capacity() * 96
    }
    pub fn edges(&self) -> usize {
        self.outs.iter().map(Vec::len).sum()
    }
    fn bearing(&self, from: usize, next: usize) -> f64 {
        let a = self.xy[from];
        let mut cur = next;
        let mut run = (self.xy[next][0] - a[0]).hypot(self.xy[next][1] - a[1]);
        for _ in 0..40 {
            if run >= 14. || self.outs[cur].len() != 1 {
                break;
            }
            let n = self.outs[cur][0];
            run += (self.xy[n][0] - self.xy[cur][0]).hypot(self.xy[n][1] - self.xy[cur][1]);
            cur = n;
        }
        (self.xy[cur][1] - a[1]).atan2(self.xy[cur][0] - a[0])
    }
    pub fn options(&self, node: usize, heading: f64) -> Vec<OptionTurn> {
        let scored = self.outs[node]
            .iter()
            .map(|&n| {
                let d = self.bearing(node, n) - heading;
                (n, d.sin().atan2(d.cos()))
            })
            .collect::<Vec<_>>();
        if scored.is_empty() {
            return Vec::new();
        }
        let mut straight = 0;
        for i in 1..scored.len() {
            // Source reduce retains the first on an exact tie.
            if scored[i].1.abs() < scored[straight].1.abs() {
                straight = i;
            }
        }
        let mut out = Vec::with_capacity(3);out.push(OptionTurn {
            turn: 0,
            node: scored[straight].0,
        });
        let mut left = None;
        let mut right = None;
        for (i, &(_, a)) in scored.iter().enumerate() {
            if i == straight {
                continue;
            }
            if a > 0. {
                if left.is_none_or(|j: usize| a > scored[j].1) {
                    left = Some(i);
                }
            } else if right.is_none_or(|j: usize| a < scored[j].1) {
                right = Some(i);
            }
        }
        if let Some(i) = left {
            out.push(OptionTurn {
                turn: 1,
                node: scored[i].0,
            });
        }
        if let Some(i) = right {
            out.push(OptionTurn {
                turn: -1,
                node: scored[i].0,
            });
        }
        out
    }
}
pub struct Route {
    pub points: Vec<Point>,
    pub stations: Vec<f64>,
    pub angles: Vec<f64>,
    pub nodes: Vec<usize>,
    budget: GraphBudget,
    memory: GraphMemory,
}
impl Route {
    fn new(budget: &GraphBudget) -> Result<Self> {
        Ok(Self {
            points: Vec::new(),
            stations: Vec::new(),
            angles: Vec::new(),
            nodes: Vec::new(),
            budget: budget.clone(),
            memory: budget.reserve_memory(size_of::<Self>())?,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.points.capacity() * 16
            + (self.stations.capacity() + self.angles.capacity() + self.nodes.capacity()) * 8
    }
    pub fn reserve(&mut self, additional: usize) -> Result<()> {
        let need = self
            .points
            .len()
            .checked_add(additional)
            .ok_or(NetworkError::Limit("tram open route length"))?;
        if need <= self.points.capacity() {
            return Ok(());
        }
        let capacity = need
            .max(32)
            .checked_next_power_of_two()
            .ok_or(NetworkError::Limit("tram open route storage"))?;
        let memory = self
            .budget
            .reserve_memory(size_of::<Self>() + capacity * 40)?;
        // All four replacements coexist with the old charged route; allocation
        // refusal leaves both the path and its exclusive ownership unchanged.
        fn copied<T: Copy>(old: &[T], capacity: usize) -> Result<Vec<T>> {
            let mut v = Vec::new();
            v.try_reserve_exact(capacity)
                .map_err(|_| NetworkError::Limit("tram open route allocation"))?;
            v.extend_from_slice(old);
            Ok(v)
        }
        let points = copied(&self.points, capacity)?;
        let stations = copied(&self.stations, capacity)?;
        let angles = copied(&self.angles, capacity)?;
        let nodes = copied(&self.nodes, capacity)?;
        self.points = points;
        self.stations = stations;
        self.angles = angles;
        self.nodes = nodes;
        self.memory = memory;
        Ok(())
    }
    fn push(&mut self, node: usize, p: Point) -> Result<()> {
        if self.nodes.last() == Some(&node) {
            return Ok(());
        }
        self.reserve(1)?;
        let n = self.points.len();
        let (s, a) = if let Some(q) = self.points.last() {
            (
                self.length() + (p[0] - q[0]).hypot(p[1] - q[1]),
                (p[1] - q[1]).atan2(p[0] - q[0]),
            )
        } else {
            (0., 0.)
        };
        self.points.push(p);
        self.nodes.push(node);
        self.stations.push(s);
        self.angles.push(a);
        if n == 1 {
            self.angles[0] = a;
        }
        Ok(())
    }
    pub fn length(&self) -> f64 {
        self.stations.last().copied().unwrap_or(0.)
    }
    pub fn at(&self, s: f64) -> Part {
        let mut lo = 1;
        let mut hi = self.points.len() - 1;
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.stations[mid] < s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let a = self.points[lo - 1];
        let b = self.points[lo];
        let den = self.stations[lo] - self.stations[lo - 1];
        let t = (s - self.stations[lo - 1]) / if den == 0. { 1. } else { den };
        Part {
            x: a[0] + (b[0] - a[0]) * t,
            y: a[1] + (b[1] - a[1]) * t,
            angle: self.angles[lo],
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub movement: f64,
    pub wet: f64,
    pub turn: f64,
    pub brake: bool,
    pub aim: Option<(f64, f64)>,
}
/// Progress of a rostered driver. Station and halt remain in line coordinates.
#[derive(Debug, Default, serde::Serialize)]
pub struct Duty {
    pub served: u32,
    pub missed: u32,
    pub exchanged: bool,
    pub overspeed_s: f64,
    pub warning: f64,
    pub closing: f64,
    pub obstructed: u8,
    /// Zero selects all doors. Otherwise one bit per released portal.
    pub released: u8,
    pub demand: bool,
    pub automatic: bool,
    pub strokes: [f64; 6],
}
impl Duty {
    pub fn close_doors(&mut self) {
        self.strokes = std::array::from_fn(|i|if self.released==0 || self.released&(1<<i)!=0 {0.8} else {0.});
        self.released=0;
        self.demand=false;
        self.closing = 0.8;
    }
    /// Closing time left per portal. Reversing one door does not release
    /// another door which already proved closed.
    pub fn advance_doors(&mut self, dt: f64, occupied: u8) {
        self.obstructed = 0;
        self.closing = 0.;
        for (i, t) in self.strokes.iter_mut().enumerate() {
            if *t > 0. && occupied & (1 << i) != 0 {
                self.obstructed |= 1 << i;
                *t = (*t + dt).min(0.8);
            } else {
                *t = (*t - dt).max(0.);
            }
            self.closing = self.closing.max(*t);
        }
    }
}

#[test]
fn first_only_does_not_open_or_check_other_thresholds() {
    let mut run=Duty{released:1,..Default::default()};
    run.close_doors();
    run.advance_doors(0.2,62);
    assert_eq!(run.obstructed,0);
    assert_eq!(run.strokes[1..],[0.;5]);
    assert!(run.strokes[0]>0.);
}
#[test]
fn rear_threshold_holds_traction_until_clear() {
    let mut run = Duty::default();
    run.close_doors();
    run.advance_doors(0.4, 0);
    run.advance_doors(0.4, 32);
    assert_eq!(run.strokes, [0., 0., 0., 0., 0., 0.8]);
    assert_eq!(run.obstructed, 32);
    run.advance_doors(0.6, 33);
    assert_eq!(run.obstructed, 32);
    assert!(run.closing > 0.);
    run.advance_doors(0.8, 0);
    assert_eq!(run.closing, 0.);
    assert_eq!(run.obstructed, 0);
}
pub struct Drive {
    pub duty: Option<Duty>,
    pub t15: Option<super::t15::Controller>,
    pub route: Route,
    pub options: Vec<OptionTurn>,
    pub preference: i8,
    pub junction: f64,
    pub locked: bool,
    pub doors: bool,
    pub hit: f64,
    pub coasting: bool,
    pending: Option<usize>,
    turning: f64,
    _memory: GraphMemory,
}
impl Drive {
    pub fn lay(
        line: &Line,
        station: f64,
        net: &TrackNet,
        budget: &GraphBudget,
    ) -> Result<(Self, f64)> {
        let s0 = line.wrap(station - 60.);
        let mut i = 0;
        while i < line.points.len() - 2 && line.stations[i + 1] <= s0 {
            i += 1;
        }
        let start = 60. + s0 - line.stations[i];
        let mut route = Route::new(budget)?;
        route.push(net.node(line.points[i])?, line.points[i])?;
        for _ in 0..2 * line.points.len() {
            if route.length() >= start + HALF + 15. {
                break;
            }
            i = if i + 1 >= line.points.len() { 1 } else { i + 1 };
            route.push(net.node(line.points[i])?, line.points[i])?;
        }
        if route.points.len() < 2 {
            return Err(NetworkError::Invalid("tram open initial route"));
        }
        let mut drive = Self {
            duty: None,
            t15: None,
            route,
            options: Vec::with_capacity(3),
            preference: 0,
            junction: f64::INFINITY,
            locked: false,
            doors: false,
            hit: 0.,
            coasting: false,
            pending: None,
            turning: 0.,
            _memory: budget.reserve_memory(
                size_of::<Self>() - size_of::<Route>() + 6 * size_of::<OptionTurn>()+net.outs.iter().map(Vec::len).max().unwrap_or(0)*size_of::<(usize,f64)>(),
            )?,
        };
        drive.extend(start, net)?;
        Ok((drive, start))
    }
    pub fn choose(&mut self, turn: i8) {
        if self.options.iter().any(|o| o.turn == turn) {
            self.preference = turn;
        }
    }
    fn nudge(&mut self, step: f64) {
        let mut turns = self.options.iter().map(|o| o.turn).collect::<Vec<_>>();
        turns.sort();
        if let Some(i) = turns.iter().position(|&t| t == self.preference) {
            let n = i as isize + step as isize;
            if n >= 0 && (n as usize) < turns.len() {
                self.preference = turns[n as usize];
            }
        }
    }
    pub fn reserve_step(&mut self) -> Result<()> {
        if self.duty.is_some() { return Ok(()); }
        self.route.reserve(400)
    }
    fn extend(&mut self, station: f64, net: &TrackNet) -> Result<()> {
        if self.duty.is_some() { return Ok(()); }
        let front = station + HALF;
        for _ in 0..400 {
            if self.route.length() >= front + 350. {
                break;
            }
            let node = *self.route.nodes.last().unwrap();
            let outs = &net.outs[node];
            if outs.is_empty() {
                break;
            }
            if outs.len() == 1 {
                self.route.push(outs[0], net.xy[outs[0]])?;
                continue;
            }
            if self.pending != Some(node) {
                let a = self.route.at((self.route.length() - 10.).max(0.));
                let b = net.xy[node];
                self.options = net.options(node, (b[1] - a.y).atan2(b[0] - a.x));
                self.pending = Some(node);
                self.preference = 0;
            }
            if self.route.length() - front > 25. {
                break;
            }
            let pick = self
                .options
                .iter()
                .find(|o| o.turn == self.preference)
                .or_else(|| self.options.iter().find(|o| o.turn == 0))
                .or_else(|| self.options.first())
                .ok_or(NetworkError::Invalid("tram junction"))?;
            self.route.push(pick.node, net.xy[pick.node])?;
            self.pending = None;
            self.options.clear();
            self.preference = 0;
        }
        self.junction = if self.pending.is_some() {
            self.route.length() - front
        } else {
            f64::INFINITY
        };
        Ok(())
    }
    /// Gap provider reads the already-filed Source spatial frame. No service,
    /// route, schedule, RNG or second physics authority is hidden in it.
    pub fn update(
        &mut self,
        state: (&mut f64, &mut f64),
        heading: f64,
        dt: f64,
        ctl: Controls,
        net: &TrackNet,
        gap: impl FnOnce(&Route, f64, f64) -> Option<(super::TramId, f64)>,
    ) -> Result<Option<super::TramId>> {
        let (station, speed) = state;
        let mut turn = if ctl.turn == 0. {
            0.
        } else {
            ctl.turn.signum()
        };
        if let Some((h, mag)) = ctl.aim
            && mag > 0.5
        {
            let d = h - heading;
            let off = d.sin().atan2(d.cos());
            self.choose(if off.abs() < 0.5 {
                0
            } else if off > 0. {
                1
            } else {
                -1
            });
            turn = 0.;
        }
        if turn != self.turning && turn != 0. {
            self.nudge(turn);
        }
        self.turning = turn;
        if let Some(c) = &mut self.t15 { c.tick_panel(dt); }
        if self.locked {
            if let Some(c) = &mut self.t15 {
                c.park();
            }
            *speed = 0.;
            self.extend(*station, net)?;
            return Ok(None);
        }
        if let Some(c) = &mut self.t15 {
            c.wet = ctl.wet;
            *speed = c.step(*speed, dt, ctl.movement, ctl.brake);
        } else {
            let a = if ctl.brake {
                -3.2
            } else if ctl.movement > 0. {
                1.25 * (1. - 0.6 * *speed / 19.)
            } else if ctl.movement < 0. {
                -1.5
            } else {
                -0.12
            };
            *speed = (*speed + a * dt).clamp(0., 19.);
        }
        let mut travel = *speed * dt;
        let hit = gap(&self.route, *station + HALF, 6. + travel);
        let mut wait = None;
        if let Some((id, d)) = hit {
            wait = Some(id);
            if travel > (d - 2.).max(0.) {
                if *speed > 3. {
                    self.hit = self.hit.max(*speed);
                }
                travel = (d - 2.).max(0.);
                *speed = if dt > 0. {
                    (*speed).min(travel / dt)
                } else {
                    0.
                };
            }
        }
        *station += travel;
        self.extend(*station, net)?;
        Ok(wait)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.route.retained_bytes() - size_of::<Route>()
            + self.options.capacity() * size_of::<OptionTurn>()
    }
}
