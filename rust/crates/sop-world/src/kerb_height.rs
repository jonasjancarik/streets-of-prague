//! Exact scalar kerbDrop.ts samplers over complete owned source raster data.
//! The Canvas/chamfer raster producer and effective caller inputs are separate.
use crate::road_height::Side;
use serde::Deserialize;
pub(crate) const JOIN_FAR: f64 = 24.;
pub(crate) const FADE_PAD: f64 = JOIN_FAR + 1.;
pub const KERB_HEIGHT: f64 = 0.12;
#[derive(Deserialize)]
pub struct Fade {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
}
#[derive(Deserialize)]
pub struct Input {
    #[serde(rename = "box")]
    pub box_: [f64; 4],
    pub w: usize,
    pub h: usize,
    pub drop: Vec<u8>,
    pub fade: Option<Fade>,
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub cells: usize,
    pub bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cells: 16 * 1024 * 1024,
            bytes: 64 * 1024 * 1024,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum PrepareError {
    Invalid,
    Limit,
}
#[derive(Debug, PartialEq, Eq)]
pub enum QueryError<E> {
    Invalid,
    Base(E),
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Lowered {
    at: [f64; 2],
    out: [f64; 2],
    along: [f64; 2],
    half: f64,
}
impl Lowered {
    fn offsets(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.at[0], y - self.at[1]);
        let depth = dx * self.out[0] + dy * self.out[1];
        let side = (dx * self.along[0] + dy * self.along[1]).abs();
        (depth, side)
    }

    /// Keep a relocated post off the lowered kerb and the 80 cm
    /// guidance strip leading from it onto the pavement. The last
    /// quarter-metre step of zebra::tactile can pass the 4 m mark.
    pub(crate) fn crossing_landing(&self, x: f64, y: f64) -> bool {
        let (depth, side) = self.offsets(x, y);
        ((-1.0..=1.5).contains(&depth) && side <= self.half)
            || ((0.0..=4.25).contains(&depth) && side <= 0.4)
    }

    pub(crate) fn valid(&self) -> bool {
        self.at.iter().copied().all(finite) && self.half.is_finite() && self.half > 0.
            && [self.out,self.along].iter().all(|v| (v[0].hypot(v[1])-1.).abs() < 1e-6)
    }
}
pub struct Raster {
    pub(crate) lowered: Vec<Lowered>,
    input: Input,
}
fn finite(v: f64) -> bool {
    v.is_finite() && v.abs() <= 1e6
}
impl Raster {
    /// Takes ownership only of complete recorded/qualified source arrays. None
    /// fade certifies the actual source no-fade result, not an absent join tile.
    pub fn new(input: Input, limits: Limits) -> Result<Self, PrepareError> {
        let max = Limits::default();
        if limits.cells > max.cells || limits.bytes > max.bytes {
            return Err(PrepareError::Limit);
        }
        let [x0, y0, x1, y1] = input.box_;
        if !input.box_.into_iter().all(finite) || x1 <= x0 || y1 <= y0 {
            return Err(PrepareError::Invalid);
        }
        if input.w < 2
            || input.h < 2
            || input.w != ((x1 - x0) * 4.).ceil() as usize
            || input.h != ((y1 - y0) * 4.).ceil() as usize
            || input.w.checked_mul(input.h) != Some(input.drop.len())
        {
            return Err(PrepareError::Invalid);
        }
        let mut cells = input.drop.len();
        let mut bytes = std::mem::size_of::<Self>()
            .checked_add(input.drop.capacity())
            .ok_or(PrepareError::Limit)?;
        if let Some(f) = &input.fade {
            if f.w < 2
                || f.h < 2
                || f.w != (x1 - x0 + 2. * FADE_PAD).ceil() as usize
                || f.h != (y1 - y0 + 2. * FADE_PAD).ceil() as usize
                || f.w.checked_mul(f.h) != Some(f.cells.len())
            {
                return Err(PrepareError::Invalid);
            }
            cells = cells
                .checked_add(f.cells.len())
                .ok_or(PrepareError::Limit)?;
            bytes = bytes
                .checked_add(f.cells.capacity())
                .ok_or(PrepareError::Limit)?;
        }
        if cells > limits.cells || bytes > limits.bytes {
            return Err(PrepareError::Limit);
        }
        Ok(Self { input, lowered: Vec::new() })
    }
    pub fn source(&self) -> &Input {
        &self.input
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.lowered.capacity() * size_of::<Lowered>()
            + self.input.drop.capacity()
            + self.input.fade.as_ref().map_or(0, |f| f.cells.capacity())
    }
    // Source lowerAt. Intersecting ramps take the deepest lowering once.
    pub(crate) fn lower_at(&self, x: f64, y: f64) -> Result<f64, QueryError<()>> {
        if !finite(x) || !finite(y) { return Err(QueryError::Invalid); }
        let mut low = 0_f64;
        for e in &self.lowered {
            let (d, s) = e.offsets(x, y);
            if !(-1.0..=1.5).contains(&d) || s > e.half+1. { continue; }
            low = low.max(((1.5-d)/1.2).min(1.) * (e.half+1.-s).min(1.));
        }
        if low == 0. { return Ok(0.); }
        Ok(low * (KERB_HEIGHT-0.02) * self.street_depth(x,y)?)
    }
    pub fn drop_at(&self, x: f64, y: f64) -> Result<f64, QueryError<()>> {
        if !finite(x) || !finite(y) {
            return Err(QueryError::Invalid);
        }
        let k = &self.input;
        Ok(self.lower_at(x,y)?.max(bilinear(
            &k.drop,
            k.w,
            k.h,
            (x - k.box_[0]) * 4. - 0.5,
            (y - k.box_[1]) * 4. - 0.5,
        ) * (KERB_HEIGHT / 255.)))
    }
    pub fn street_depth(&self, x: f64, y: f64) -> Result<f64, QueryError<()>> {
        if !finite(x) || !finite(y) {
            return Err(QueryError::Invalid);
        }
        Ok(depth_from(self.input.box_, self.input.fade.as_ref(), x, y))
    }
}
// Caller has validated the complete source shape and finite coordinates. Shared
// with kerbDrop preparation so the producer and scalar never invent two fades.
pub(crate) fn depth_from(box_: [f64; 4], fade: Option<&Fade>, x: f64, y: f64) -> f64 {
    fade.map_or(1., |f| {
        bilinear(
            &f.cells,
            f.w,
            f.h,
            (x - box_[0] + FADE_PAD) * 1. - 0.5,
            (y - box_[1] + FADE_PAD) * 1. - 0.5,
        ) / 255.
    })
}
fn bilinear(c: &[u8], w: usize, h: usize, u: f64, v: f64) -> f64 {
    let u = u.max(0.).min((w - 1) as f64);
    let v = v.max(0.).min((h - 1) as f64);
    let i = (u.floor() as usize).min(w - 2);
    let j = (v.floor() as usize).min(h - 2);
    let a = u - i as f64;
    let b = v - j as f64;
    let at = j * w + i;
    (c[at] as f64 * (1. - a) + c[at + 1] as f64 * a) * (1. - b)
        + (c[at + w] as f64 * (1. - a) + c[at + w + 1] as f64 * a) * b
}
/// Exact withKerbs: omitted side stays omitted, base first, every side lowered.
/// None raster means certified source absence, never missing/unready data.
pub fn with_kerbs<E>(
    k: Option<&Raster>,
    x: f64,
    y: f64,
    side: Option<Side>,
    mut base: impl FnMut(f64, f64, Option<Side>) -> Result<f64, E>,
) -> Result<f64, QueryError<E>> {
    if !finite(x) || !finite(y) {
        return Err(QueryError::Invalid);
    }
    let h = base(x, y, side).map_err(QueryError::Base)?;
    match k {
        None => Ok(h),
        Some(k) => Ok(h - k.drop_at(x, y).map_err(|_| QueryError::Invalid)?),
    }
}
pub fn street_depth(k: Option<&Raster>, x: f64, y: f64) -> Result<f64, QueryError<()>> {
    if !finite(x) || !finite(y) {
        return Err(QueryError::Invalid);
    }
    k.map_or(Ok(0.), |k| k.street_depth(x, y))
}

#[cfg(test)]
mod crossing_tests {
    use super::*;
    #[test]
    fn signs_leave_the_ramp_and_the_central_guidance_strip_clear() {
        let end = Lowered { at: [2., 1.], out: [1., 0.], along: [0., -1.], half: 2. };
        assert!(end.crossing_landing(2.5, 2.9));
        assert!(end.crossing_landing(2.5, -0.9));
        assert!(!end.crossing_landing(2.5, 3.2));
        assert!(end.crossing_landing(6.1, 1.35));
        assert!(!end.crossing_landing(6.1, 1.6));
        assert!(!end.crossing_landing(6.5, 1.));
    }

    #[test]
    fn crossing_ramps_do_not_stack_or_lift_the_street() {
        let mut raster = Raster::new(Input {
            box_: [0.,0.,4.,4.], w: 16, h: 16, drop: vec![0;256], fade: None,
        }, Limits::default()).unwrap();
        let end = Lowered { at:[2.,1.], out:[0.,1.], along:[1.,0.], half:2. };
        raster.lowered.extend([end,end]);
        assert!((raster.drop_at(2.,1.).unwrap()-0.1).abs()<1e-12);
        assert!((raster.drop_at(2.,1.9).unwrap()-0.05).abs()<1e-12);
        assert_eq!(raster.drop_at(2.,2.5),Ok(0.));
        assert!((raster.drop_at(4.5,1.).unwrap()-0.05).abs()<1e-12);
        raster.input.drop.fill(255);
        assert!((raster.drop_at(2.,1.).unwrap()-KERB_HEIGHT).abs()<1e-12);
    }
}
