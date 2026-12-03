//! Source river.json and its distance-parameterized courses. No world/clock owner.
use crate::network::{GraphBudget, GraphMemory, NetworkError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_POINTS: usize = 100_000;
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Reach {
    pub pts: Vec<[f64; 3]>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Landing {
    pub name: String,
    pub berth: [f64; 2],
    pub gate: [f64; 2],
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FerryLine {
    pub r#ref: String,
    pub name: String,
    pub colour: String,
    pub stops: Vec<Landing>,
    pub legs: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    pub mins: Vec<f64>,
    pub every: f64,
    pub hours: [f64; 2],
    #[serde(rename = "allYear")]
    pub all_year: bool,
}
#[derive(Debug, Default)]
pub struct Data {
    fairway: Vec<Reach>,
    locks: Vec<Vec<[f64; 2]>>,
    ferries: Vec<FerryLine>,
    allocation: Option<GraphMemory>,
    budget: Option<GraphBudget>,
}
#[derive(Debug)]
pub enum Error {
    Bytes,
    Json,
    Points,
    Shape,
}
impl Data {
    pub fn from_parts(
        fairway: Vec<Reach>,
        locks: Vec<Vec<[f64; 2]>>,
        ferries: Vec<FerryLine>,
    ) -> Result<Self, Error> {
        let data = Self {
            fairway,
            locks,
            ferries,
            ..Self::default()
        };
        data.validate()?;
        Ok(data)
    }
    pub fn fairway(&self) -> &[Reach] {
        &self.fairway
    }
    pub fn locks(&self) -> &[Vec<[f64; 2]>] {
        &self.locks
    }
    pub fn ferries(&self) -> &[FerryLine] {
        &self.ferries
    }

    /// The cold decoder's bounded CPU permit owns parsing scratch. Before this
    /// immutable route can escape, move its exact retained invoice into the
    /// same Graph owner. Every ferry/boat Arc then retains that one credit.
    pub fn seal(mut self, budget: &GraphBudget) -> Result<Arc<Self>, NetworkError> {
        if self.allocation.is_some() {
            return Err(NetworkError::Invalid("river already sealed"));
        }
        self.allocation = Some(budget.reserve_memory(self.retained_bytes() + 16)?);
        self.budget = Some(budget.clone());
        Ok(Arc::new(self))
    }
    pub fn owned_by(&self, budget: &GraphBudget) -> bool {
        self.allocation.is_some() && self.budget.as_ref().is_some_and(|b| b.same_owner(budget))
    }
    /// Typed Source parser output; the World loader applies independent record
    /// filtering while its cold decode permit still owns JSON scratch.
    pub fn validate(&self) -> Result<(), Error> {
        let points = self.fairway.iter().map(|r| r.pts.len()).sum::<usize>()
            + self.locks.iter().map(Vec::len).sum::<usize>()
            + self
                .ferries
                .iter()
                .flat_map(|f| &f.legs)
                .map(Vec::len)
                .sum::<usize>();
        if points > MAX_POINTS || self.ferries.len() > 64 {
            return Err(Error::Points);
        }
        if self
            .fairway
            .iter()
            .any(|r| r.pts.len() < 2 || !r.pts.iter().flatten().all(|v| v.is_finite()))
            || self
                .locks
                .iter()
                .any(|r| r.len() < 2 || !r.iter().flatten().all(|v| v.is_finite()))
            || self.ferries.iter().any(|f| {
                f.stops.len() < 2
                    || f.legs.len() != f.stops.len() - 1
                    || !f.hours.into_iter().chain([f.every]).all(f64::is_finite)
                    || f.stops
                        .iter()
                        .any(|s| !s.berth.into_iter().chain(s.gate).all(f64::is_finite))
                    || f.legs
                        .iter()
                        .any(|p| p.len() < 2 || !p.iter().flatten().all(|v| v.is_finite()))
            })
        {
            return Err(Error::Shape);
        }
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.fairway.capacity() * std::mem::size_of::<Reach>()
            + self
                .fairway
                .iter()
                .map(|r| r.pts.capacity() * 24)
                .sum::<usize>()
            + self.locks.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
            + self.locks.iter().map(|r| r.capacity() * 16).sum::<usize>()
            + self.ferries.capacity() * std::mem::size_of::<FerryLine>()
            + self
                .ferries
                .iter()
                .map(|f| {
                    f.r#ref.capacity()
                        + f.name.capacity()
                        + f.colour.capacity()
                        + f.stops.capacity() * std::mem::size_of::<Landing>()
                        + f.stops.iter().map(|s| s.name.capacity()).sum::<usize>()
                        + f.legs.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
                        + f.legs.iter().map(|p| p.capacity() * 16).sum::<usize>()
                        + f.mins.capacity() * 8
                })
                .sum::<usize>()
    }
}

/// A borrowed Source polyline's cumulative distances. Points remain in Data;
/// this owner adds only one real distance array, never a second route copy.
#[derive(Debug)]
pub struct Course {
    pub cum: Vec<f64>,
    pub length: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub ang: f64,
}
impl Course {
    pub fn new(points: &[[f64; 2]]) -> Result<Self, Error> {
        if points.len() < 2 || !points.iter().flatten().all(|v| v.is_finite()) {
            return Err(Error::Shape);
        }
        let mut cum = Vec::with_capacity(points.len());
        cum.push(0.);
        for pair in points.windows(2) {
            cum.push(
                cum.last().copied().unwrap()
                    + (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]),
            );
        }
        let length = *cum.last().unwrap();
        if !length.is_finite() || length <= 0. {
            return Err(Error::Shape);
        }
        Ok(Self { cum, length })
    }
    pub fn at(&self, points: &[[f64; 2]], s: f64) -> Point {
        let s = s.clamp(0., self.length);
        let mut lo = 1;
        let mut hi = self.cum.len() - 1;
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.cum[mid] < s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let a = points[lo - 1];
        let b = points[lo];
        let d = self.cum[lo] - self.cum[lo - 1];
        let k = (s - self.cum[lo - 1]) / if d == 0. { 1. } else { d };
        Point {
            x: a[0] + (b[0] - a[0]) * k,
            y: a[1] + (b[1] - a[1]) * k,
            ang: (b[1] - a[1]).atan2(b[0] - a[0]),
        }
    }
}
