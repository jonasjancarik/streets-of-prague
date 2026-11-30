use super::{Sampler, StepLine, Terrace};
use crate::{HeightGrid, road_height::Side};
use anyhow::{Result, ensure};
#[derive(Debug, PartialEq, Eq)]
pub enum QueryError {
    Invalid,
}
/// Immutable pairing prevents a query using a prepared index with another tile's
/// lattice/terraces. Input readiness and revision certification belong to its host.
pub struct SourceSampler<'a> {
    grid: &'a HeightGrid,
    terraces: &'a [Terrace],
    corner: [f64; 2],
    reference: f64,
    prepared: Sampler,
}
impl<'a> SourceSampler<'a> {
    pub fn new(
        grid: &'a HeightGrid,
        terraces: &'a [Terrace],
        lines: &[StepLine],
        corner: [f64; 2],
        reference: f64,
        unit: f64,
    ) -> Result<Self> {
        ensure!(
            corner.into_iter().all(|v| v.is_finite() && v.abs() <= 1e6),
            "terrain origin bounds"
        );
        Ok(Self {
            grid,
            terraces,
            corner,
            reference,
            prepared: Sampler::new(grid, terraces, lines, reference, unit)?,
        })
    }
    pub fn sample(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
    ) -> std::result::Result<f64, QueryError> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        let side = match side {
            None | Some(Side::False) => None,
            Some(Side::True) => Some(1),
            Some(Side::Label(v)) => Some(v),
        };
        Ok(self
            .prepared
            .sample(self.grid, self.terraces, self.corner, x, y, side))
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.prepared.retained_bytes()
    }
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn origin(&self) -> [f64; 2] {
        self.corner
    }
    pub fn has_terraces(&self) -> bool {
        !self.prepared.order.is_empty()
    }
    pub fn terrace_label(&self, x: f64, y: f64) -> std::result::Result<Option<u8>, QueryError> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        Ok(self
            .has_terraces()
            .then(|| self.prepared.side(self.terraces, x, y, None)))
    }
}
