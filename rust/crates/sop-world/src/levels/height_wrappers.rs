//! Source wrapper call contracts paired with their immutable preparation input.
use super::{Grade, Grades, Ramp, Ramps};
use crate::road_height::Side;
use anyhow::{Result, ensure};
#[derive(Debug, PartialEq)]
pub enum HeightQueryError<E> {
    Invalid,
    Base(E),
}
fn query(x: f64, y: f64, reference: f64) -> bool {
    [x, y, reference]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
}
pub struct SourceRamps<'a> {
    ramps: &'a [Ramp],
    prepared: Ramps,
    reference: f64,
}
impl<'a> SourceRamps<'a> {
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn new(ramps: &'a [Ramp], reference: f64) -> Result<Self> {
        ensure!(query(0., 0., reference), "ramp reference bounds");
        Ok(Self {
            ramps,
            prepared: Ramps::new(ramps)?,
            reference,
        })
    }
    pub fn sample<E>(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
        mut base: impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, E>,
    ) -> std::result::Result<f64, HeightQueryError<E>> {
        if !query(x, y, self.reference) {
            return Err(HeightQueryError::Invalid);
        }
        // withRamps is an identity if empty; its installed two-argument callback
        // deliberately drops incoming side for measured base calls.
        let side = if self.ramps.is_empty() { side } else { None };
        self.prepared
            .sample_fallible(self.ramps, || base(x, y, side), x, y, self.reference)
            .map_err(HeightQueryError::Base)
    }
}
pub struct SourceGrades<'a> {
    parts: &'a [Grade],
    prepared: Grades,
    level: i32,
    reference: f64,
}
impl<'a> SourceGrades<'a> {
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn new(parts: &'a [Grade], level: i32, reference: f64) -> Result<Self> {
        ensure!(query(0., 0., reference), "grade reference bounds");
        Ok(Self {
            parts,
            prepared: Grades::new(parts)?,
            level,
            reference,
        })
    }
    pub fn sample<E>(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
        mut base: impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, E>,
    ) -> std::result::Result<f64, HeightQueryError<E>> {
        if !query(x, y, self.reference) {
            return Err(HeightQueryError::Invalid);
        }
        let bypass = matches!(side, Some(Side::True | Side::Label(1))).then_some(1);
        self.prepared
            .sample_fallible(
                self.parts,
                || base(x, y, side),
                [x, y],
                self.level,
                bypass,
                self.reference,
            )
            .map_err(HeightQueryError::Base)
    }
}
