//! Source signals.ts timing and route braking. The caller supplies actual Clock.t.
//! This table neither advances time nor creates posts, actors or visual readiness.
use crate::{network::*, routing::Route, traffic::SignalAhead};
use std::mem::size_of;

const AMBER: f64 = 3.;
const CLEAR: f64 = 2.;
const READY: f64 = 1.5;
const LOOK: f64 = 70.;

#[derive(Clone, Copy, Debug)]
pub struct Junction {
    pub green: [f64; 2],
    pub offset: f64,
}
#[derive(Debug)]
pub struct CarSignal {
    pub edge: String,
    pub stop: f64,
    pub junction: usize,
    pub phase: u8,
    pub poles: Vec<Point>,
}
#[derive(Clone, Copy, Debug)]
pub struct WalkHead {
    pub junction: usize,
    pub phase: u8,
    pub point: Point,
    pub heading: f64,
}
#[derive(Debug)]
pub struct WalkSignal {
    pub edge: String,
    pub heads: Vec<WalkHead>,
}
#[derive(Debug, Default)]
pub struct Definitions {
    pub junctions: Vec<Junction>,
    pub cars: Vec<CarSignal>,
    pub walks: Vec<WalkSignal>,
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub junctions: usize,
    pub edges: usize,
    pub heads: usize,
    pub text_bytes: usize,
    pub bytes: usize,
    pub query_legs: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            junctions: 4096,
            edges: 16384,
            heads: 65536,
            text_bytes: 256,
            bytes: 16 * 1024 * 1024,
            query_legs: 4096,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Counts {
    pub junctions: usize,
    pub car_edges: usize,
    pub car_heads: usize,
    pub walk_edges: usize,
    pub walk_heads: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    Green,
    Amber,
    Red,
    Ready,
}
impl Light {
    pub const fn code(self) -> u8 {
        match self {
            Self::Green => 0,
            Self::Amber => 1,
            Self::Red => 2,
            Self::Ready => 3,
        }
    }
}

pub struct Catalogue {
    source: Definitions,
    cars: Vec<usize>,
    walks: Vec<usize>,
    // Walk heads belong to drive edges. Match footway entrances by position.
    by_x: Vec<(u16, u16)>,
    limits: Limits,
    counts: Counts,
    bytes: usize,
    _allocation: crate::network::OwnedAllocation,
}
fn invalid(s: &'static str) -> NetworkError {
    NetworkError::Invalid(s)
}
fn limit(s: &'static str) -> NetworkError {
    NetworkError::Limit(s)
}
fn add(n: usize, m: usize) -> Result<usize, NetworkError> {
    n.checked_add(m).ok_or_else(|| limit("signal bytes"))
}
fn array(n: usize, size: usize) -> Result<usize, NetworkError> {
    n.checked_mul(size).ok_or_else(|| limit("signal bytes"))
}
fn point(p: Point) -> bool {
    p.into_iter().all(|n| n.is_finite() && n.abs() <= 1e6)
}
impl Catalogue {
    pub fn prepare(
        budget: &GraphBudget,
        source: Definitions,
        limits: Limits,
    ) -> Result<Self, NetworkError> {
        if limits.junctions > 4096
            || limits.edges > 16384
            || limits.heads > 65536
            || limits.text_bytes > 256
            || limits.bytes > 16 * 1024 * 1024
            || source.junctions.len() > limits.junctions
            || source.cars.len() > limits.edges
            || source.walks.len() > limits.edges
            || limits.query_legs == 0
            || limits.query_legs > 4096
        {
            return Err(limit("signal counts/query legs"));
        }
        let valid = |j: usize, p: u8| j < source.junctions.len() && p <= 1;
        if source.junctions.iter().any(|j| {
            j.green
                .into_iter()
                .any(|v| !v.is_finite() || v <= 0. || v > 3600.)
                || !j.offset.is_finite()
                || j.offset.abs() > 1e9
        }) {
            return Err(invalid("signal junction"));
        }
        let mut counts = Counts {
            junctions: source.junctions.len(),
            car_edges: source.cars.len(),
            walk_edges: source.walks.len(),
            ..Default::default()
        };
        let text = |s: &str| !s.is_empty() && s.len() <= limits.text_bytes;
        let mut bytes = size_of::<Self>();
        bytes = add(
            bytes,
            array(source.junctions.capacity(), size_of::<Junction>())?,
        )?;
        bytes = add(
            bytes,
            array(source.cars.capacity(), size_of::<CarSignal>())?,
        )?;
        bytes = add(
            bytes,
            array(source.walks.capacity(), size_of::<WalkSignal>())?,
        )?;
        for s in &source.cars {
            if !text(&s.edge)
                || !s.stop.is_finite()
                || s.stop < 0.
                || s.stop > 1e6
                || !valid(s.junction, s.phase)
                || s.poles.iter().any(|p| !point(*p))
            {
                return Err(invalid("car signal"));
            }
            counts.car_heads = add(counts.car_heads, s.poles.len())?;
            bytes = add(
                add(bytes, s.edge.capacity())?,
                array(s.poles.capacity(), size_of::<Point>())?,
            )?;
        }
        for s in &source.walks {
            if !text(&s.edge)
                || s.heads.iter().any(|h| {
                    !valid(h.junction, h.phase) || !point(h.point) || !h.heading.is_finite()
                })
            {
                return Err(invalid("walk signal"));
            }
            counts.walk_heads = add(counts.walk_heads, s.heads.len())?;
            bytes = add(
                add(bytes, s.edge.capacity())?,
                array(s.heads.capacity(), size_of::<WalkHead>())?,
            )?;
        }
        let heads = add(counts.car_heads, counts.walk_heads)?;
        if heads > limits.heads {
            return Err(limit("signal heads"));
        }
        bytes = add(
            bytes,
            array(
                add(source.cars.len(), source.walks.len())?,
                size_of::<usize>(),
            )?,
        )?;
        bytes = add(bytes, array(counts.walk_heads, size_of::<(u16, u16)>())?)?;
        if bytes > limits.bytes {
            return Err(limit("signal retained bytes"));
        }
        let allocation = budget.reserve_owned(heads, bytes)?;
        let mut by_x = Vec::new();
        by_x.try_reserve_exact(counts.walk_heads).map_err(|_| limit("walk head index"))?;
        if by_x.capacity() != counts.walk_heads { return Err(limit("walk head capacity")); }
        // The validated maxima are 16384 rows and 65536 total heads.
        for (i, row) in source.walks.iter().enumerate() {
            by_x.extend((0..row.heads.len()).map(|j| (i as u16, j as u16)));
        }
        by_x.sort_unstable_by(|&(i,j), &(k,l)| {
            source.walks[i as usize].heads[j as usize].point[0]
                .total_cmp(&source.walks[k as usize].heads[l as usize].point[0])
                .then((i,j).cmp(&(k,l)))
        });
        let mut cars = Vec::new();
        cars.try_reserve_exact(source.cars.len())
            .map_err(|_| limit("signal lookup allocation"))?;
        cars.extend(0..source.cars.len());
        cars.sort_unstable_by(|a, b| source.cars[*a].edge.cmp(&source.cars[*b].edge));
        let mut walks = Vec::new();
        walks
            .try_reserve_exact(source.walks.len())
            .map_err(|_| limit("signal lookup allocation"))?;
        walks.extend(0..source.walks.len());
        walks.sort_unstable_by(|a, b| source.walks[*a].edge.cmp(&source.walks[*b].edge));
        if cars.capacity() != source.cars.len() || walks.capacity() != source.walks.len() {
            return Err(limit("signal lookup capacity"));
        }
        if cars
            .windows(2)
            .any(|p| source.cars[p[0]].edge == source.cars[p[1]].edge)
            || walks
                .windows(2)
                .any(|p| source.walks[p[0]].edge == source.walks[p[1]].edge)
        {
            return Err(invalid("duplicate signal edge"));
        }
        Ok(Self {
            source,
            cars,
            walks,
            by_x,
            limits,
            counts,
            bytes,
            _allocation: allocation,
        })
    }
    pub fn counts(&self) -> Counts {
        self.counts
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn definitions(&self) -> &Definitions {
        &self.source
    }
    pub fn signal(&self, id: &str) -> Option<&CarSignal> {
        self.cars
            .binary_search_by(|i| self.source.cars[*i].edge.as_str().cmp(id))
            .ok()
            .map(|n| &self.source.cars[self.cars[n]])
    }
    pub fn walk(&self, id: &str) -> Option<&WalkSignal> {
        self.walks
            .binary_search_by(|i| self.source.walks[*i].edge.as_str().cmp(id))
            .ok()
            .map(|n| &self.source.walks[self.walks[n]])
    }
    pub fn near_walk_head(&self, at: Point, radius: f64) -> bool {
        let head = |&(i,j): &(u16,u16)| self.source.walks[i as usize].heads[j as usize];
        let start = self.by_x.partition_point(|key| head(key).point[0] < at[0] - radius);
        self.by_x[start..].iter().map(head).take_while(|h| h.point[0] <= at[0] + radius)
            .any(|h| (h.point[1] - at[1]).abs() <= radius)
    }
    pub fn crossing(&self, at: Point, direction: f64) -> Option<WalkHead> {
        let head = |&(i,j): &(u16,u16)| self.source.walks[i as usize].heads[j as usize];
        let start = self.by_x.partition_point(|key| head(key).point[0] < at[0] - 2.5);
        let mut best = None;
        let mut limit = 2.5 * 2.5;
        for h in self.by_x[start..].iter().map(head) {
            let dx = h.point[0] - at[0];
            if dx > 2.5 { break; }
            let dy = h.point[1] - at[1];
            let d = dx * dx + dy * dy;
            // A head faces back along the crossing. Reject the opposite
            // entrance and footways running along the kerb.
            if d < limit && (direction - h.heading).cos() < -0.8 {
                best = Some(h);
                limit = d;
            }
        }
        best
    }
    pub fn light(&self, junction: usize, phase: u8, time: f64) -> Result<Light, NetworkError> {
        let j = self
            .source
            .junctions
            .get(junction)
            .ok_or_else(|| invalid("signal junction index"))?;
        if phase > 1 || !time.is_finite() {
            return Err(invalid("signal phase/time"));
        }
        let cycle = j.green[0] + j.green[1] + 2. * (AMBER + CLEAR);
        let start = if phase == 1 {
            j.green[0] + AMBER + CLEAR
        } else {
            0.
        };
        let green = j.green[usize::from(phase)];
        let t = time + j.offset - start;
        if !t.is_finite() {
            return Err(invalid("signal time overflow"));
        }
        // Literal source two JS remainder operations, including negative times.
        let k = ((t % cycle) + cycle) % cycle;
        Ok(if k < green {
            Light::Green
        } else if k < green + AMBER {
            Light::Amber
        } else if k > cycle - READY {
            Light::Ready
        } else {
            Light::Red
        })
    }
    /// Read-only source Signals.ahead. `time` is the same actual Clock.t used by
    /// this traffic update; no accumulated dt, per-car clock or random choice.
    #[allow(clippy::too_many_arguments)] // Source query inputs plus explicit graph/time ownership.
    pub fn ahead(
        &self,
        graph: &DriveGraph,
        route: &Route,
        front: f64,
        speed: f64,
        time: f64,
        reckless: bool,
    ) -> Result<SignalAhead, NetworkError> {
        if !graph.owns_edge(route.head())
            || !front.is_finite()
            || front < 0.
            || !speed.is_finite()
            || !(speed * speed).is_finite()
            || !time.is_finite()
        {
            return Err(invalid("signal route/input owner"));
        }
        let (mut d, mut from, mut held) = (0., route.station(), false);
        for (i, leg) in route.legs().iter().enumerate() {
            if d >= LOOK {
                break;
            }
            if i >= self.limits.query_legs {
                return Err(limit("signal route legs"));
            }
            if let Some(e) = leg.edge() {
                if !graph.owns_edge(e) {
                    return Err(invalid("foreign signal route edge"));
                }
                if let Some(sig) = self.signal(&e.raw().id) {
                    let at = (e.path().length() - sig.stop)
                        .max(leg.start())
                        .min(leg.end());
                    let gap = d + at - from - front;
                    let show = if at >= from {
                        self.light(sig.junction, sig.phase, time)?
                    } else {
                        Light::Green
                    };
                    if show != Light::Green && gap < LOOK {
                        held = true;
                        let brake = speed * speed / (2. * gap.max(0.1));
                        let threshold = if show == Light::Amber {
                            if reckless { 1. } else { 3.5 }
                        } else {
                            7.
                        };
                        if gap > -0.5 && brake < threshold {
                            return Ok(SignalAhead {
                                distance: gap.max(0.),
                                held,
                            });
                        }
                    }
                }
            }
            d += leg.end() - from;
            from = route.legs().get(i + 1).map_or(0., |l| l.start());
        }
        Ok(SignalAhead {
            distance: f64::INFINITY,
            held,
        })
    }
}
