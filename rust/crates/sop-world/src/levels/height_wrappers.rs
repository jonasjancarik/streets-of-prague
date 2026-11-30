//! Source wrapper call contracts paired with their immutable preparation input.
use super::{Grade, Grades, Ramp, Ramps};
use crate::road_height::Side;
use crate::source_data::Slice;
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
    ramps: Slice<'a, Ramp>,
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
            ramps: Slice::Borrowed(ramps),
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
            .sample_fallible(&self.ramps, || base(x, y, side), x, y, self.reference)
            .map_err(HeightQueryError::Base)
    }
    pub(crate) fn owns_source(&self) -> bool {
        self.ramps.is_owned()
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.prepared.bytes()
            + self.ramps.owned_bytes()
            + if self.ramps.is_owned() {
                self.ramps.iter().map(|r| r.pts.capacity() * 24).sum()
            } else {
                0
            }
    }
}
pub struct SourceGrades<'a> {
    parts: Slice<'a, Grade>,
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
            parts: Slice::Borrowed(parts),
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
                &self.parts,
                || base(x, y, side),
                [x, y],
                self.level,
                bypass,
                self.reference,
            )
            .map_err(HeightQueryError::Base)
    }
    pub(crate) fn owns_source(&self) -> bool {
        self.parts.is_owned()
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.prepared.retained_bytes() + self.parts.owned_bytes()
    }
}
impl SourceRamps<'static> {
    pub fn new_owned(ramps: Vec<Ramp>, reference: f64) -> Result<Self> {
        ensure!(
            ramps.capacity() * std::mem::size_of::<Ramp>() <= 64 * 1024 * 1024,
            "owned ramp allocation budget"
        );
        let borrowed = SourceRamps::new(&ramps, reference)?;
        let prepared = borrowed.prepared;
        Ok(Self {
            ramps: Slice::Owned(ramps),
            reference,
            prepared,
        })
    }
}
impl SourceGrades<'static> {
    pub fn new_owned(parts: Vec<Grade>, level: i32, reference: f64) -> Result<Self> {
        ensure!(
            parts.capacity() * std::mem::size_of::<Grade>() <= 64 * 1024 * 1024,
            "owned grade allocation budget"
        );
        let borrowed = SourceGrades::new(&parts, level, reference)?;
        let prepared = borrowed.prepared;
        Ok(Self {
            parts: Slice::Owned(parts),
            reference,
            level,
            prepared,
        })
    }
}
