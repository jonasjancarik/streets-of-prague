//! Source Terrarium sampling, road levelling, edgeGrid and blendHeights.
use super::{
    generator::{Generator, Inputs},
    geometry::*,
    vector::Point,
};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, sync::Arc};
#[cfg(any(feature = "compat", feature = "landmark-assets"))]
pub fn decode_dem(bytes: &[u8]) -> Result<Vec<f32>> {
    ensure!(bytes.len() <= 1024 * 1024, "Source Terrarium encoded bound");
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let (w, h) = reader.into_dimensions()?;
    ensure!(w == 256 && h == 256, "Source Terrarium dimensions");
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(256);
    limits.max_alloc = Some(3 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode()?.to_rgba8();
    Ok(image
        .pixels()
        .map(|p| f32::from(p[0]) * 256. + f32::from(p[1]) + f32::from(p[2]) / 256. - 32768.)
        .collect())
}
#[derive(Clone, Copy)]
struct Road {
    a: Point,
    b: Point,
    r: f64,
}
fn pixel(proj: &crate::geo::LocalProjection, p: Point) -> Result<Point> {
    let q = proj.to_lon_lat(p[0], p[1])?;
    Ok([
        (q[0] + 180.) / 360. * 1048576. - 0.5,
        (1. - q[1].to_radians().tan().asinh() / std::f64::consts::PI) / 2. * 1048576. - 0.5,
    ])
}
fn hill(
    proj: &crate::geo::LocalProjection,
    p: Point,
    tiles: &BTreeMap<(u32, u32), Arc<Vec<f32>>>,
) -> Result<f64> {
    let [px, py] = pixel(proj, p)?;
    let (ix, iy) = (px.floor() as i64, py.floor() as i64);
    let (fx, fy) = (px - ix as f64, py - iy as f64);
    let value = |x: i64, y: i64| -> Result<f64> {
        let (tx, ty) = (x.div_euclid(256), y.div_euclid(256));
        let t = tiles
            .get(&(u32::try_from(tx)?, u32::try_from(ty)?))
            .context("Source Terrarium sample missing")?;
        Ok(f64::from(
            t[(y.rem_euclid(256) * 256 + x.rem_euclid(256)) as usize],
        ))
    };
    Ok(
        (value(ix, iy)? * (1. - fx) + value(ix + 1, iy)? * fx) * (1. - fy)
            + (value(ix, iy + 1)? * (1. - fx) + value(ix + 1, iy + 1)? * fx) * fy,
    )
}
impl<S: Inputs> Generator<S> {
    pub async fn heights(&mut self, i: i32, j: i32) -> Result<Option<Vec<u16>>> {
        let s = &self.setup;
        let n = s.grid[0] as usize;
        let step = s.grid[1];
        ensure!(
            n as f64 == s.grid[0] && n * n <= 1024 * 1024,
            "Source country terrain grid"
        );
        let b = [
            r2(f64::from(i) * s.tile - s.origin[0]),
            r2(f64::from(j) * s.tile - s.origin[1]),
            r2((f64::from(i) + 1.) * s.tile - s.origin[0]),
            r2((f64::from(j) + 1.) * s.tile - s.origin[1]),
        ];
        let [x0, y0, x1, y1] = b;
        let padded = [x0 - 40., y0 - 40., x1 + 40., y1 + 40.];
        let corners = [
            [padded[0], padded[1]],
            [padded[2], padded[1]],
            [padded[0], padded[3]],
            [padded[2], padded[3]],
        ]
        .map(|p| pixel(&self.projection, p));
        let corners = corners.into_iter().collect::<Result<Vec<_>>>()?;
        let first = std::array::from_fn::<_, 2, _>(|a| {
            ((corners.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min) - 1.) / 256.).floor()
                as i64
        });
        let last = std::array::from_fn::<_, 2, _>(|a| {
            ((corners
                .iter()
                .map(|p| p[a])
                .fold(f64::NEG_INFINITY, f64::max)
                + 2.)
                / 256.)
                .floor() as i64
        });
        ensure!(
            (last[0] - first[0] + 1) * (last[1] - first[1] + 1) <= 16,
            "Source elevation tile envelope"
        );
        let _dem_rows = self.hold(16 * 128)?;
        let mut tiles = BTreeMap::new();
        let mut missing = false;
        for x in first[0]..=last[0] {
            for y in first[1]..=last[1] {
                let key = (u32::try_from(x)?, u32::try_from(y)?);
                let dem = if let Some(at) = self.dems.iter().position(|(k, _)| *k == key) {
                    let row = self.dems.remove(at);
                    let v = row.1.clone();
                    self.dems.push(row);
                    v
                } else {
                    let v = self
                        .source
                        .elevation(
                            12,
                            key.0,
                            key.1,
                            self.limit.saturating_sub(self.retained_bytes()),
                        )
                        .await?
                        .map(|v| {
                            ensure!(v.len() == 256 * 256, "Source Terrarium decoded shape");
                            Ok(Arc::new(v))
                        })
                        .transpose()?;
                    if self.dems.len() == 48 {
                        self.dems.remove(0);
                    }
                    self.dems.push((key, v.clone()));
                    v
                };
                if let Some(dem) = dem {
                    tiles.insert(key, dem);
                } else {
                    missing = true;
                }
            }
        }
        if missing {
            return Ok(None);
        }
        let chunks = self.chunks_over(padded).await?;
        let stubs = self.stubs_near(padded, 0.).await?;
        let _stubs = self.hold(
            stubs.capacity() * std::mem::size_of::<super::joins::Stub>()
                + stubs.iter().map(super::memory::stub_heap).sum::<usize>(),
        )?;
        self.check_extra(n * n * 8 + 16384)?;
        let available = self
            .limit
            .saturating_sub(self.retained_bytes() + n * n * 8 + 16384);
        let mut references = 0usize;
        let across = ((x1 - x0 + 80.) / 25.).ceil() as i64;
        let mut near: BTreeMap<i64, Vec<Road>> = BTreeMap::new();
        let mut lay = |pts: &[Point], r: f64| -> Result<()> {
            for p in pts.windows(2) {
                let b = box_of(p);
                let far = r + 9.;
                if !meet(b, padded, 0.) {
                    continue;
                }
                let road = Road {
                    a: p[0],
                    b: p[1],
                    r,
                };
                for cx in (((b[0] - far - padded[0]) / 25.).floor() as i64).max(0)
                    ..=(((b[2] + far - padded[0]) / 25.).floor() as i64).min(across - 1)
                {
                    for cy in (((b[1] - far - padded[1]) / 25.).floor() as i64).max(0)
                        ..=(((b[3] + far - padded[1]) / 25.).floor() as i64).min(across - 1)
                    {
                        references = references
                            .checked_add(1)
                            .context("country terrain cell references")?;
                        ensure!(
                            references.checked_mul(256).is_some_and(|n| n <= available),
                            "country terrain cell before allocation"
                        );
                        let list = near.entry(cy * across + cx).or_default();
                        ensure!(list.len() < 100000, "Source terrain road cell bound");
                        list.push(road);
                    }
                }
            }
            Ok(())
        };
        for c in chunks {
            for e in &c.edges {
                if meet(e.bounds, padded, 0.) {
                    lay(&e.line.pts, e.width / 2.)?;
                }
            }
        }
        for stub in stubs {
            for pts in &stub.outside {
                lay(pts, stub.half[0].max(stub.half[1]))?;
            }
        }
        let mut out = vec![0; n * n];
        let mut work = 0usize;
        for row in 0..n {
            for col in 0..n {
                let x = if col == n - 1 {
                    x1
                } else {
                    x0 + col as f64 * step
                };
                let y = if row == n - 1 {
                    y1
                } else {
                    y0 + row as f64 * step
                };
                let mut h = hill(&self.projection, [x, y], &tiles)?;
                let mut past = 9.;
                let mut on = None;
                let key = ((y - padded[1]) / 25.).floor() as i64 * across
                    + ((x - padded[0]) / 25.).floor() as i64;
                for road in near.get(&key).map(Vec::as_slice).unwrap_or(&[]) {
                    work += 1;
                    ensure!(work <= 50000000, "Source terrain levelling work");
                    let dx = road.b[0] - road.a[0];
                    let dy = road.b[1] - road.a[1];
                    let div = dx * dx + dy * dy;
                    let t = (((x - road.a[0]) * dx + (y - road.a[1]) * dy)
                        / if div == 0. { 1. } else { div })
                    .clamp(0., 1.);
                    let p = [road.a[0] + dx * t, road.a[1] + dy * t];
                    let d = (p[0] - x).hypot(p[1] - y) - road.r;
                    if d < past {
                        past = d;
                        on = Some(p);
                    }
                }
                if let Some(p) = on {
                    let k = ((past - 1.) / 8.).clamp(0., 1.);
                    let own = k * k * (3. - 2. * k);
                    h = hill(&self.projection, p, &tiles)? * (1. - own) + h * own;
                }
                out[row * n + col] =
                    round((h + self.setup.lift - 100.) * 10.).clamp(0., 65535.) as u16;
            }
        }
        Ok(Some(out))
    }
    pub async fn edge_height(&mut self, i: i32, j: i32, reference: f64) -> Result<Vec<u16>> {
        let n = self.setup.grid[0] as usize;
        if self.setup.cols == 0 || self.setup.rows == 0 {
            if let Some(hills) = self.heights(i, j).await? {
                return Ok(hills);
            }
            self.check_extra(n * n * 2)?;
            return Ok(vec![round((reference - 100.) * 10.) as u16; n * n]);
        }
        let ci = i.clamp(0, self.setup.cols as i32 - 1);
        let cj = j.clamp(0, self.setup.rows as i32 - 1);
        let from = self
            .source
            .height(ci, cj, self.limit.saturating_sub(self.retained_bytes()))
            .await?
            .context("Source original terrain unavailable")?;
        ensure!(from.len() >= n * n, "Source original terrain shape");
        let _from = self.hold(from.capacity() * 2)?;
        let hills = self.heights(i, j).await?;
        self.check_extra(hills.as_ref().map_or(0, |h| h.capacity() * 2) + n * n * 2)?;
        let mut out = vec![0; n * n];
        for b in 0..n {
            for a in 0..n {
                let row = if j < 0 {
                    0
                } else if i64::from(j) >= i64::from(self.setup.rows) {
                    n - 1
                } else {
                    b
                };
                let col = if i < 0 {
                    0
                } else if i64::from(i) >= i64::from(self.setup.cols) {
                    n - 1
                } else {
                    a
                };
                let flat = from[row * n + col];
                out[b * n + a] = if let Some(hills) = &hills {
                    let x = (f64::from(i) + a as f64 / (n - 1) as f64) * self.setup.tile;
                    let y = (f64::from(j) + b as f64 / (n - 1) as f64) * self.setup.tile;
                    let d = 0f64
                        .max(-x)
                        .max(x - f64::from(self.setup.cols) * self.setup.tile)
                        .hypot(
                            0f64.max(-y)
                                .max(y - f64::from(self.setup.rows) * self.setup.tile),
                        );
                    let k = (d / 500.).min(1.);
                    let w = k * k * (3. - 2. * k);
                    round(f64::from(flat) * (1. - w) + f64::from(hills[b * n + a]) * w) as u16
                } else {
                    flat
                };
            }
        }
        Ok(out)
    }
}

/// Ordinary Source height bytes. The exact known grid length is admitted before
/// allocation; gzip is only the existing index transport format.
pub fn encode_height(samples: &[u16], gzip: bool) -> Result<Vec<u8>> {
    ensure!(
        samples.len() <= 1024 * 1024,
        "country height encoding grid bound"
    );
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    if !gzip {
        return Ok(bytes);
    }
    use std::io::Write;
    let capacity = bytes.len() + bytes.len() / 1000 + 128;
    let mut writer =
        flate2::write::GzEncoder::new(Vec::with_capacity(capacity), flate2::Compression::default());
    writer.write_all(&bytes)?;
    let out = writer.finish()?;
    ensure!(
        out.capacity() <= 2 * capacity,
        "country gzip output growth envelope"
    );
    Ok(out)
}
