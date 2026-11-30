//! Source Footfall density and roadNoise, independent of actors/rendering/audio.
//! Raster and graph preparation happen before these bounded allocation-free queries.
use serde::Deserialize;
use sop_core::{interaction::distance, network::DriveEdge};
pub const MAX_CELLS: usize = 4_194_304;
pub const MAX_META_BYTES: usize = 16 * 1024;
pub const ROAD_QUERY_WORK: usize = 65_536;
pub const SOURCE_INITIAL_BUSY: f64 = 0.5;
pub const SOURCE_INITIAL_ROAD: f64 = 0.0;
const QUIET: f64 = 0.036;
const BUILT_UP_BUSY: f64 = 0.01;
const RADIUS: f64 = 150.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidMetadata,
    InvalidRaster,
    InvalidPoint,
    InvalidBeyond,
    MissingBeyond,
    NoSamples,
    Limit,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Debug, Deserialize)]
pub struct FootfallMeta {
    size: [usize; 2],
    r#box: [f64; 4],
    cell: f64,
}
impl FootfallMeta {
    pub fn new(size: [usize; 2], r#box: [f64; 4], cell: f64) -> Result<Self, Error> {
        let m = Self { size, r#box, cell };
        m.validate()?;
        Ok(m)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_META_BYTES {
            return Err(Error::Limit);
        }
        let m: Self = serde_json::from_slice(bytes).map_err(|_| Error::InvalidMetadata)?;
        m.validate()?;
        Ok(m)
    }
    fn validate(&self) -> Result<(), Error> {
        let [w, h] = self.size;
        if w == 0
            || h == 0
            || !self.cell.is_finite()
            || self.cell <= 0.0
            || self.r#box.iter().any(|v| !v.is_finite() || v.abs() > 1e9)
        {
            return Err(Error::InvalidMetadata);
        }
        if w.checked_mul(h).is_none_or(|n| n > MAX_CELLS) {
            return Err(Error::Limit);
        }
        if ![
            self.r#box[0] + w as f64 * self.cell,
            self.r#box[3] - h as f64 * self.cell,
        ]
        .into_iter()
        .all(f64::is_finite)
        {
            return Err(Error::InvalidMetadata);
        }
        Ok(())
    }
    pub fn size(&self) -> [usize; 2] {
        self.size
    }
    pub fn r#box(&self) -> [f64; 4] {
        self.r#box
    }
    pub fn cell(&self) -> f64 {
        self.cell
    }
}
/// Source main's builtUp map lookup, with an independently qualified coverage state.
/// An unprepared country tile is not a checked absence in that map.
#[derive(Clone, Copy, Debug)]
pub enum Beyond {
    BuiltUp(f64),
    CheckedSourceAbsent,
    Missing,
}
struct Raster {
    meta: FootfallMeta,
    shares: Vec<f32>,
    offsets: Vec<[f64; 2]>,
}
pub struct FootfallMap {
    raster: Option<Raster>,
}
impl FootfallMap {
    /// Actual completed source loadFootfall catch only; never use for pending data.
    pub fn source_failed_load() -> Self {
        Self { raster: None }
    }
    pub fn from_red(meta: FootfallMeta, png_size: [usize; 2], red: &[u8]) -> Result<Self, Error> {
        meta.validate()?;
        let [pw, ph] = png_size;
        if pw == 0
            || ph == 0
            || pw
                .checked_mul(ph)
                .is_none_or(|n| n > MAX_CELLS || n != red.len())
        {
            return Err(Error::InvalidRaster);
        }
        let [w, h] = meta.size;
        let mut shares = vec![0.0; w * h];
        for y in 0..h.min(ph) {
            for x in 0..w.min(pw) {
                let v = f64::from(red[y * pw + x]) / 255.0;
                shares[y * w + x] = (v * v) as f32;
            }
        }
        // drawImage(img,0,0) is not scaled to metadata size: excess is cropped and
        // uncovered canvas pixels remain transparent black before red extraction.
        let step = meta.cell.max(RADIUS / 12.0);
        let mut offsets = Vec::with_capacity(625);
        let mut dx = -RADIUS;
        let mut work = 0;
        while dx <= RADIUS {
            let mut dy = -RADIUS;
            while dy <= RADIUS {
                work += 1;
                if work > 625 {
                    return Err(Error::Limit);
                }
                if dx * dx + dy * dy <= RADIUS * RADIUS {
                    offsets.push([dx, dy]);
                }
                dy += step;
            }
            dx += step;
        }
        if offsets.is_empty() {
            return Err(Error::NoSamples);
        }
        Ok(Self {
            raster: Some(Raster {
                meta,
                shares,
                offsets,
            }),
        })
    }
    pub fn source_fallback(&self) -> bool {
        self.raster.is_none()
    }
    pub fn sample_count(&self) -> usize {
        self.raster.as_ref().map_or(0, |r| r.offsets.len())
    }
    pub fn retained_bytes(&self) -> usize {
        self.raster
            .as_ref()
            .map_or(0, |r| r.shares.len() * 4 + r.offsets.capacity() * 16)
    }
    pub fn shares(&self) -> Option<&[f32]> {
        self.raster.as_ref().map(|r| r.shares.as_slice())
    }
    pub fn meta(&self) -> Option<&FootfallMeta> {
        self.raster.as_ref().map(|r| &r.meta)
    }
    pub fn at(
        &self,
        x: f64,
        y: f64,
        mut beyond: impl FnMut(f64, f64) -> Beyond,
    ) -> Result<f64, Error> {
        self.at_mode(x, y, Some(&mut beyond))
    }
    /// Explicit source Footfall with beyond=null, not main.ts's country hook.
    pub fn at_clamped(&self, x: f64, y: f64) -> Result<f64, Error> {
        self.at_mode(x, y, None)
    }
    fn at_mode(
        &self,
        x: f64,
        y: f64,
        beyond: Option<&mut dyn FnMut(f64, f64) -> Beyond>,
    ) -> Result<f64, Error> {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::InvalidPoint);
        }
        let Some(r) = &self.raster else {
            return Ok(QUIET);
        };
        let m = &r.meta;
        let [w, h] = m.size;
        let x0 = m.r#box[0];
        let y1 = m.r#box[3];
        if let Some(beyond) = beyond
            && (x < x0 || y > y1 || x > x0 + w as f64 * m.cell || y < y1 - h as f64 * m.cell)
        {
            return match beyond(x, y) {
                Beyond::BuiltUp(v) if v.is_finite() && v >= 0.0 => Ok(v * BUILT_UP_BUSY),
                Beyond::BuiltUp(_) => Err(Error::InvalidBeyond),
                Beyond::CheckedSourceAbsent => Ok(0.0),
                Beyond::Missing => Err(Error::MissingBeyond),
            };
        }
        let fx = (x - x0) / m.cell - 0.5;
        let fy = (y1 - y) / m.cell - 0.5;
        if !fx.is_finite() || !fy.is_finite() {
            return Err(Error::InvalidPoint);
        }
        let i = fx.floor();
        let j = fy.floor();
        let tx = fx - i;
        let ty = fy - j;
        let c = |a: f64, b: f64| {
            f64::from(
                r.shares[b.clamp(0.0, (h - 1) as f64) as usize * w
                    + a.clamp(0.0, (w - 1) as f64) as usize],
            )
        };
        Ok((c(i, j) * (1.0 - tx) + c(i + 1.0, j) * tx) * (1.0 - ty)
            + (c(i, j + 1.0) * (1.0 - tx) + c(i + 1.0, j + 1.0) * tx) * ty)
    }
    pub fn around_150(
        &self,
        x: f64,
        y: f64,
        mut beyond: impl FnMut(f64, f64) -> Beyond,
    ) -> Result<f64, Error> {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::InvalidPoint);
        }
        let Some(r) = &self.raster else {
            return Ok(QUIET);
        };
        let mut sum = 0.0;
        for [dx, dy] in &r.offsets {
            sum += self.at_mode(x + dx, y + dy, Some(&mut beyond))?;
        }
        Ok(sum / r.offsets.len() as f64)
    }
    pub fn busy_150(
        &self,
        x: f64,
        y: f64,
        beyond: impl FnMut(f64, f64) -> Beyond,
    ) -> Result<f64, Error> {
        Ok((self.around_150(x, y, beyond)? / 0.2).clamp(0.0, 1.0))
    }
    pub fn around_clamped_150(&self, x: f64, y: f64) -> Result<f64, Error> {
        let Some(r) = &self.raster else {
            return Ok(QUIET);
        };
        let mut sum = 0.0;
        for [dx, dy] in &r.offsets {
            sum += self.at_clamped(x + dx, y + dy)?;
        }
        Ok(sum / r.offsets.len() as f64)
    }
}
fn road_weight(hw: &str) -> f64 {
    match hw {
        "motorway" | "trunk" | "primary" => 1.0,
        "motorway_link" | "trunk_link" | "primary_link" => 0.8,
        "secondary" => 0.6,
        "secondary_link" => 0.5,
        _ => 0.0,
    }
}
pub fn road_noise<'a>(
    edges: impl IntoIterator<Item = &'a DriveEdge>,
    x: f64,
    y: f64,
) -> Result<f64, Error> {
    if !x.is_finite() || !y.is_finite() {
        return Err(Error::InvalidPoint);
    }
    let mut most = 0.0;
    let mut work = 0usize;
    for e in edges {
        work += 1;
        if work > ROAD_QUERY_WORK {
            return Err(Error::Limit);
        }
        let raw = e.raw();
        let w = road_weight(&raw.hw);
        if w <= most {
            continue;
        }
        let mut d = f64::INFINITY;
        for p in raw.pts.windows(2) {
            work += 1;
            if work > ROAD_QUERY_WORK {
                return Err(Error::Limit);
            }
            let [ax, ay] = p[0];
            let [bx, by] = p[1];
            let dx = bx - ax;
            let dy = by - ay;
            let len = dx * dx + dy * dy;
            let s = if len != 0.0 {
                (((x - ax) * dx + (y - ay) * dy) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dist = distance(ax + s * dx - x, ay + s * dy - y);
            if dist.is_nan() {
                return Err(Error::InvalidPoint);
            }
            d = d.min(dist);
        }
        let near = ((150.0 - d) / (150.0 - 40.0)).clamp(0.0, 1.0);
        most = most.max(w * near * near * (3.0 - 2.0 * near));
    }
    Ok(most)
}
/// Source busyT cadence only. Owners keep their last successful cached values;
/// this helper never turns the source initial constants into ready spatial data.
pub struct RefreshCadence {
    remaining: f64,
}
impl RefreshCadence {
    pub fn new() -> Self {
        Self { remaining: 0.0 }
    }
    pub fn advance(&mut self, render_dt: f64) -> Result<bool, Error> {
        if !render_dt.is_finite() || render_dt < 0.0 {
            return Err(Error::InvalidPoint);
        }
        self.remaining -= render_dt;
        if self.remaining < 0.0 {
            self.remaining = 0.5;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    pub fn remaining(&self) -> f64 {
        self.remaining
    }
}
impl Default for RefreshCadence {
    fn default() -> Self {
        Self::new()
    }
}
