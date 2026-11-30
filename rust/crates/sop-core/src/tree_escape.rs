//! Source treeEscape.ts only. Native raster cells/registries and movement hook
//! admission are separate owners; ordinary Physical never invents begin/end.
use crate::{
    driving::Car,
    interaction::distance,
    network::{GraphBudget, OwnedAllocation},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
}
#[derive(Debug)]
struct Object {
    shape: Shape,
    _allocation: OwnedAllocation,
}
/// Actual source object identity. Equal geometry from a new tile build is a
/// distinct object; aliases retain the same immutable data and its budget lease.
#[derive(Clone, Debug)]
pub struct Trunk(Arc<Object>);
impl Trunk {
    pub fn retained_bytes() -> usize {
        std::mem::size_of::<Object>() + 2 * std::mem::size_of::<usize>()
    }
    pub fn new(shape: Shape, budget: &GraphBudget) -> Result<Self, Error> {
        if ![shape.x, shape.y, shape.radius]
            .into_iter()
            .all(f64::is_finite)
            || shape.radius < 0.
        {
            return Err(Error::Invalid);
        }
        let allocation = budget
            .reserve_owned(1, Self::retained_bytes())
            .map_err(|_| Error::Limit)?;
        Ok(Self(Arc::new(Object {
            shape,
            _allocation: allocation,
        })))
    }
    pub fn shape(&self) -> Shape {
        self.0.shape
    }
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl PartialEq for Trunk {
    fn eq(&self, other: &Self) -> bool {
        self.same(other)
    }
}
impl Eq for Trunk {}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Body {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub half_length: f64,
    pub half_width: f64,
    pub level: Option<i32>,
}
impl Body {
    /// The current owned sample rectangle, not a lookup by nominal class.
    pub fn from_car(car: &Car, level: Option<i32>) -> Result<Self, Error> {
        let d = car.dimensions();
        let b = Self {
            x: car.x,
            y: car.y,
            h: car.h,
            half_length: d.length / 2.,
            half_width: d.width / 2.,
            level,
        };
        b.valid()?;
        Ok(b)
    }
    fn valid(self) -> Result<(), Error> {
        if [self.x, self.y, self.h, self.half_length, self.half_width]
            .into_iter()
            .all(f64::is_finite)
            && self.half_length > 0.
            && self.half_width > 0.
        {
            Ok(())
        } else {
            Err(Error::Invalid)
        }
    }
    pub fn distance_to(self, x: f64, y: f64) -> Result<f64, Error> {
        self.valid()?;
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Invalid);
        }
        let (dx, dy) = (x - self.x, y - self.y);
        let (c, s) = (self.h.cos(), self.h.sin());
        // Preserve Math.max NaN propagation at the invalid arithmetic boundary.
        let a = (dx * c + dy * s).abs() - self.half_length;
        let b = (dy * c - dx * s).abs() - self.half_width;
        let along = if a.is_nan() { a } else { a.max(0.) };
        let across = if b.is_nan() { b } else { b.max(0.) };
        let d = distance(along, across);
        if d.is_nan() {
            Err(Error::Invalid)
        } else {
            Ok(d)
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct TreeEscape {
    ignored: Option<Trunk>,
    direction: i8,
    tree: Option<Trunk>,
    touched: Option<Trunk>,
    time: f64,
    gap: f64,
    x: f64,
    y: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Snapshot<'a> {
    pub ignored: Option<&'a Trunk>,
    pub direction: i8,
    pub tree: Option<&'a Trunk>,
    pub touched: Option<&'a Trunk>,
    pub time: f64,
    pub gap: f64,
    pub x: f64,
    pub y: f64,
    pub seeking: bool,
}
impl TreeEscape {
    pub fn ignored(&self) -> Option<&Trunk> {
        self.ignored.as_ref()
    }
    pub fn seeking(&self) -> bool {
        self.direction != 0 && self.ignored.is_none()
    }
    pub fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            ignored: self.ignored.as_ref(),
            direction: self.direction,
            tree: self.tree.as_ref(),
            touched: self.touched.as_ref(),
            time: self.time,
            gap: self.gap,
            x: self.x,
            y: self.y,
            seeking: self.seeking(),
        }
    }
    /// Only after raw occupancy is nonzero. A missing unique owner does not
    /// suppress the cell; overlaps/walls remain solid even at equal coordinates.
    pub fn ignores(&self, trunk: Option<&Trunk>) -> bool {
        matches!((self.ignored.as_ref(),trunk),(Some(a),Some(b))if a.same(b))
    }
    pub fn begin(&mut self, body: Body, direction: i8) -> Result<(), Error> {
        body.valid()?;
        if !(-1..=1).contains(&direction) {
            return Err(Error::Invalid);
        }
        let clear = if let Some(trunk) = self.ignored.as_ref() {
            let s = trunk.shape();
            body.level.unwrap_or(0) != 0 || body.distance_to(s.x, s.y)? > s.radius + 0.15
        } else {
            false
        };
        if clear {
            self.ignored = None;
        }
        if direction == 0 || direction != self.direction {
            self.tree = None;
        }
        self.direction = direction;
        self.touched = None;
        Ok(())
    }
    pub fn hit(&mut self, trunk: Option<&Trunk>) {
        if let Some(trunk) = trunk
            && (self.touched.is_none() || self.tree.as_ref().is_some_and(|t| t.same(trunk)))
            && self.touched.as_ref().is_none_or(|t| !t.same(trunk))
        {
            self.touched = Some(trunk.clone());
        }
    }
    pub fn end(&mut self, body: Body, dt: f64) -> Result<(), Error> {
        if !self.seeking() {
            return Ok(());
        }
        if ![body.x, body.y, dt].into_iter().all(f64::is_finite) || dt < 0. {
            return Err(Error::Invalid);
        }
        let moved = distance(body.x - self.x, body.y - self.y) > 0.45;
        if self
            .touched
            .as_ref()
            .is_some_and(|t| self.tree.as_ref().is_none_or(|old| !old.same(t)) || moved)
        {
            self.tree = self.touched.clone();
            self.x = body.x;
            self.y = body.y;
            self.time = 0.;
            self.gap = 0.;
            return Ok(());
        }
        if self.tree.is_none() {
            return Ok(());
        }
        let gap = if self.touched.is_some() {
            0.
        } else {
            self.gap + dt
        };
        if !gap.is_finite() {
            return Err(Error::Invalid);
        }
        if moved || gap > 0.45 {
            self.gap = gap;
            self.tree = None;
            return Ok(());
        }
        let time = self.time + dt;
        if !time.is_finite() {
            return Err(Error::Invalid);
        }
        self.gap = gap;
        self.time = time;
        if self.touched.is_some() && self.time >= 1. {
            self.ignored = self.touched.clone();
            self.tree = None;
        }
        Ok(())
    }
}
