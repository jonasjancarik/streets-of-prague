//! Ordered source road-surface sampling. Packed file decoding and native world
//! readiness are separate: a missing file must not manufacture an empty list.
use crate::road_height::Side;
use crate::source_data::Slice;
use anyhow::{Result, ensure};
use serde::Deserialize;
mod reader;
mod trial;
pub use trial::{Survey, SURVEY_LIMIT};
pub use reader::{File, Tile, read};

#[derive(Clone, Debug, Deserialize)]
pub struct Patch {
    pub id: String,
    pub r#box: [f64; 4],
    pub n: [usize; 2],
    pub weights: Vec<u8>,
    pub heights: Option<Vec<f64>>,
    pub z: Option<[f64; 6]>,
    #[serde(rename = "lowerOnly")]
    pub lower_only: Option<bool>,
}

/// Borrow the complete ordered patches; no copy, sorting or query allocation.
pub struct Prepared<'a> {
    patches: Slice<'a, Patch>,
    indices: Option<&'a [usize]>,
    reference: f64,
}
#[derive(Debug, PartialEq)]
pub enum QueryError<B, L> {
    Invalid,
    Base(B),
    Label(L),
}
impl<'a> Prepared<'a> {
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn new(patches: &'a [Patch], reference: f64) -> Result<Self> {
        Self::indexed(patches, None, reference)
    }
    fn indexed(patches: &'a [Patch], indices: Option<&'a [usize]>, reference: f64) -> Result<Self> {
        let count = indices.map_or(patches.len(), <[usize]>::len);
        ensure!(count <= 128, "road surface patch-count budget");
        ensure!(
            indices.is_none_or(|a| a.iter().all(|&i| i < patches.len())),
            "road surface patch index"
        );
        let prepared = Self {
            patches: Slice::Borrowed(patches),
            indices,
            reference,
        };
        ensure!(
            reference.is_finite() && reference.abs() <= 1e6,
            "road surface reference bounds"
        );
        let mut bytes =
            count * std::mem::size_of::<Patch>() + indices.map_or(0, std::mem::size_of_val);
        for i in 0..count {
            let p = prepared.patch(i);
            let [nx, ny] = p.n;
            ensure!(
                (2..=128).contains(&nx) && (2..=128).contains(&ny),
                "road surface dimensions"
            );
            ensure!(p.id.len() <= 4096, "road surface id budget");
            let [x0, y0, x1, y1] = p.r#box;
            ensure!(
                p.r#box
                    .iter()
                    .all(|v| v.is_finite() && v.fract() == 0. && v.abs() <= 1e6)
                    && x1 - x0 == (nx - 1) as f64
                    && y1 - y0 == (ny - 1) as f64,
                "road surface box"
            );
            ensure!(p.weights.len() == nx * ny, "road surface weight shape");
            ensure!(
                p.weights.iter().enumerate().all(|(i, &w)| w == 0
                    || (i >= nx && i < nx * (ny - 1) && i % nx != 0 && i % nx != nx - 1)),
                "road surface boundary weights"
            );
            match (&p.heights, &p.z) {
                (Some(h), None) => ensure!(
                    h.len() == nx * ny
                        && h.iter().all(|v| v.is_finite())
                        && p.lower_only != Some(false),
                    "road surface height shape"
                ),
                (None, Some(z)) => {
                    ensure!(z.iter().all(|v| v.is_finite()), "road surface polynomial")
                }
                _ => anyhow::bail!("road surface requires exactly one height representation"),
            }
            bytes = bytes
                .checked_add(p.id.capacity())
                .and_then(|n| n.checked_add(p.weights.capacity()))
                .and_then(|n| n.checked_add(p.heights.as_ref().map_or(0, |h| h.capacity() * 8)))
                .ok_or_else(|| anyhow::anyhow!("road surface byte overflow"))?;
        }
        ensure!(
            bytes <= 32 * 1024 * 1024,
            "road surface retained-byte budget"
        );
        Ok(prepared)
    }
    pub(crate) fn count(&self) -> usize {
        self.indices.map_or(self.patches.len(), <[usize]>::len)
    }
    fn patch(&self, index: usize) -> &Patch {
        &self.patches[self.indices.map_or(index, |a| a[index])]
    }
    pub(crate) fn boxes(&self) -> impl Iterator<Item = [f64; 4]> + '_ {
        (0..self.count()).map(|i| self.patch(i).r#box)
    }

    /// A worker may release the file after accepting its own ordered fits.
    /// Invoice repeated indices repeatedly, without copying unrelated tiles.
    pub fn to_tile_owned(&self, credit: usize) -> Result<Prepared<'static>> {
        let mut left = credit.min(32 * 1024 * 1024);
        for i in 0..self.count() {
            let p = self.patch(i);
            let bytes = size_of::<Patch>() + p.id.len() + p.weights.len()
                + p.heights.as_deref().map_or(0, size_of_val);
            left = left.checked_sub(bytes)
                .ok_or_else(|| anyhow::anyhow!("road survey tile credit"))?;
        }
        let mut rows = Vec::new();
        rows.try_reserve_exact(self.count())?;
        rows.extend((0..self.count()).map(|i| self.patch(i).clone()));
        let owned = Prepared::new_owned(rows, self.reference)?;
        ensure!(owned.owned_bytes() <= credit, "road survey retained credit");
        Ok(owned)
    }

    pub(crate) fn terrain(
        &self, [x, y]: [f64; 2], side: Option<u8>,
        sampler: &crate::terrain::Sampler, terraces: &[crate::terrain::Terrace],
        raw: impl Fn() -> f64,
    ) -> f64 {
        // False means automatic terrace choice, distinct from numeric zero.
        // The fit asks its base only at the original point and side.
        self.sample(x, y, side.map(Side::Label), |_, _, _| Ok::<_, ()>(raw()),
            (!terraces.is_empty()).then_some(|x, y| {
                Ok::<_, ()>(f64::from(sampler.side(terraces, x, y, None)))
            }),
        ).unwrap_or(f64::NAN)
    }
    pub(crate) fn owns_source(&self) -> bool {
        self.patches.is_owned() && self.indices.is_none()
    }
    pub(crate) fn owned_bytes(&self) -> usize {
        self.patches.owned_bytes()
            + if self.patches.is_owned() {
                self.patches
                    .iter()
                    .map(|p| {
                        p.id.capacity()
                            + p.weights.capacity()
                            + p.heights.as_ref().map_or(0, |h| h.capacity() * 8)
                    })
                    .sum::<usize>()
            } else {
                0
            }
    }

    /// An installed nonempty wrapper defaults undefined to false. An absent or
    /// empty wrapper is the original base function and preserves undefined.
    pub fn sample<B, L>(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
        mut base: impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, B>,
        mut label: Option<impl FnMut(f64, f64) -> std::result::Result<f64, L>>,
    ) -> std::result::Result<f64, QueryError<B, L>> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        if self.count() == 0 {
            return base(x, y, side).map_err(QueryError::Base);
        }
        self.at(x, y, side.unwrap_or(Side::False), 0, &mut base, &mut label)
    }
    fn at<B, L>(
        &self,
        x: f64,
        y: f64,
        side: Side,
        start: usize,
        base: &mut impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, B>,
        label: &mut Option<impl FnMut(f64, f64) -> std::result::Result<f64, L>>,
    ) -> std::result::Result<f64, QueryError<B, L>> {
        if side.truthy() {
            return base(x, y, Some(side)).map_err(QueryError::Base);
        }
        for i in start..self.count() {
            let p = self.patch(i);
            let [x0, y0, x1, y1] = p.r#box;
            if x <= x0 || x >= x1 || y <= y0 || y >= y1 {
                continue;
            }
            let u = x - x0;
            let v = y - y0;
            let col = u.floor() as usize;
            let row = v.floor() as usize;
            let n = p.n[0];
            let a = u - col as f64;
            let b = v - row as f64;
            let k = row * n + col;
            let w = |j: usize| f64::from(p.weights[j]);
            let strength = ((w(k) * (1. - a) + w(k + 1) * a) * (1. - b)
                + (w(k + n) * (1. - a) + w(k + n + 1) * a) * b)
                / 255.;
            if strength == 0. {
                continue;
            }
            if side == Side::False
                && let Some(label) = label
            {
                let value = label(x, y).map_err(QueryError::Label)?;
                if value != 0. && !value.is_nan() {
                    return base(x, y, Some(side)).map_err(QueryError::Base);
                }
            }
            if let Some(h) = &p.heights {
                let c0 = (1. - a) * (1. - b) * w(k);
                let c1 = a * (1. - b) * w(k + 1);
                let c2 = (1. - a) * b * w(k + n);
                let c3 = a * b * w(k + n + 1);
                let fitted = (c0 * h[k] + c1 * h[k + 1] + c2 * h[k + n] + c3 * h[k + n + 1])
                    / (c0 + c1 + c2 + c3)
                    - self.reference;
                let lower = p.lower_only == Some(true);
                if strength == 1. && !lower {
                    return Ok(fitted);
                }
                let below = self.at(x, y, side, i + 1, base, label)?;
                // JS Math.min propagates NaN and prefers negative zero.
                let fitted = if lower {
                    if fitted.is_nan() || below.is_nan() {
                        f64::NAN
                    } else if fitted == 0. && below == 0. {
                        f64::from_bits(fitted.to_bits() | below.to_bits())
                    } else {
                        fitted.min(below)
                    }
                } else {
                    fitted
                };
                return Ok(strength * fitted + (1. - strength) * below);
            }
            let s = 2. * u / (x1 - x0) - 1.;
            let t = 2. * v / (y1 - y0) - 1.;
            let [h, dx, dy, xx, xy, yy] = p.z.expect("validated height representation");
            let fitted = h + s * (dx + s * xx + t * xy) + t * (dy + t * yy) - self.reference;
            return if strength == 1. {
                Ok(fitted)
            } else {
                Ok(strength * fitted
                    + (1. - strength) * base(x, y, Some(side)).map_err(QueryError::Base)?)
            };
        }
        base(x, y, Some(side)).map_err(QueryError::Base)
    }
}
impl Prepared<'static> {
    pub(crate) fn prefix(mut patches:Vec<Patch>,base:Option<Self>,reference:f64,credit:usize)->Result<Option<Self>>{
        if patches.is_empty(){return Ok(base)}
        if let Some(base)=base{
            let Slice::Owned(mut rows)=base.patches else{anyhow::bail!("owned tile survey required")};
            ensure!(base.indices.is_none()&&reference==base.reference,"site survey ownership");
            patches.try_reserve_exact(rows.len())?;
            patches.append(&mut rows);
        }
        let result=Self::new_owned(patches,reference)?;
        ensure!(result.owned_bytes()<=credit,"site survey retained credit");
        Ok(Some(result))
    }
    /// Takes the complete source-ordered patch list by move, without copying it.
    pub fn new_owned(patches: Vec<Patch>, reference: f64) -> Result<Self> {
        ensure!(
            patches.capacity() * std::mem::size_of::<Patch>() <= 32 * 1024 * 1024,
            "owned road surface allocation budget"
        );
        Prepared::new(&patches, reference)?;
        ensure!(
            patches.capacity() * std::mem::size_of::<Patch>()
                + patches
                    .iter()
                    .map(|p| p.id.capacity()
                        + p.weights.capacity()
                        + p.heights.as_ref().map_or(0, |h| h.capacity() * 8))
                    .sum::<usize>()
                <= 32 * 1024 * 1024,
            "owned road surface retained-byte budget"
        );
        Ok(Self {
            patches: Slice::Owned(patches),
            indices: None,
            reference,
        })
    }
}
