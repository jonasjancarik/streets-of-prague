//! Source named towns/villages at zoom maxZoom-3, with unchanged reach rules.
use super::{
    generator::{Generator, Inputs},
    geometry::r2,
    vector::{Point, Tile},
};
use anyhow::{Result, ensure};
use serde::Serialize;
pub const OUTPUT_BYTES: usize = 256 * 1024;
#[derive(Clone, Debug, Serialize)]
pub struct Place {
    pub name: String,
    pub kind: String,
    pub at: Point,
}
pub fn place_at(places: &[Place], p: Point) -> Option<&str> {
    let mut best = None;
    let mut distance = f64::INFINITY;
    for place in places {
        let d = (place.at[0] - p[0]).hypot(place.at[1] - p[1]);
        if d < distance && d <= if place.kind == "village" { 900. } else { 2200. } {
            best = Some(place.name.as_str());
            distance = d;
        }
    }
    best
}
impl<S: Inputs> Generator<S> {
    pub async fn places(&mut self, p: Point, r: f64) -> Result<Vec<Place>> {
        self.places_limited(p, r, OUTPUT_BYTES).await
    }
    pub async fn places_limited(
        &mut self,
        p: Point,
        r: f64,
        output_limit: usize,
    ) -> Result<Vec<Place>> {
        ensure!(
            p.into_iter().all(f64::is_finite) && r.is_finite() && (0. ..=3000.).contains(&r),
            "Source place query bounds"
        );
        let z = self.archive.header.zoom[1].saturating_sub(3);
        let n = 2f64.powi(i32::from(z));
        let k = 2f64.powi(i32::from(self.archive.header.zoom[1] - z));
        let corners = [
            [p[0] - r, p[1] - r],
            [p[0] + r, p[1] - r],
            [p[0] - r, p[1] + r],
            [p[0] + r, p[1] + r],
        ]
        .map(|p| self.vector_at(p));
        let corners = corners.into_iter().collect::<Result<Vec<_>>>()?;
        let first = std::array::from_fn::<_, 2, _>(|a| {
            corners
                .iter()
                .map(|p| (p[a] / k).floor())
                .fold(f64::INFINITY, f64::min)
        });
        let last = std::array::from_fn::<_, 2, _>(|a| {
            corners
                .iter()
                .map(|p| (p[a] / k).floor())
                .fold(f64::NEG_INFINITY, f64::max)
        });
        ensure!(
            first.into_iter().all(|n| n >= 0.)
                && (last[0] - first[0] + 1.) * (last[1] - first[1] + 1.) <= 16.,
            "Source place vector span"
        );
        let mut out = Vec::<Place>::new();
        let mut strings = 0usize;
        for x in first[0] as u32..=last[0] as u32 {
            for y in first[1] as u32..=last[1] as u32 {
                let held = out.capacity() * std::mem::size_of::<Place>() + strings;
                let non_archive = self
                    .retained_bytes()
                    .saturating_sub(self.archive.retained_bytes());
                let Some(bytes) = self
                    .archive
                    .vector_limited(z, x, y, self.limit.saturating_sub(non_archive + held))
                    .await?
                else {
                    continue;
                };
                let tile = Tile::decode_places(
                    &bytes,
                    self.limit
                        .saturating_sub(self.retained_bytes() + held + bytes.capacity()),
                )?;
                let Some(layer) = tile.layers.get("places") else {
                    continue;
                };
                for f in layer.features() {
                    let f = f?;
                    let kind = f
                        .props
                        .get("kind_detail")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("");
                    if f.kind != 1
                        || f.props.get("kind").and_then(serde_json::Value::as_str)
                            != Some("locality")
                        || !matches!(kind, "city" | "town" | "village")
                    {
                        continue;
                    }
                    let Some(name) = f.props.get("name").and_then(serde_json::Value::as_str) else {
                        continue;
                    };
                    let Some(&q) = f.geometry.first().and_then(|r| r.first()) else {
                        continue;
                    };
                    let e = f64::from(layer.extent);
                    if q[0] < 0. || q[1] < 0. || q[0] >= e || q[1] >= e {
                        continue;
                    }
                    let lon = (f64::from(x) + q[0] / e) / n * 360. - 180.;
                    let lat = (std::f64::consts::PI * (1. - 2. * (f64::from(y) + q[1] / e) / n))
                        .sinh()
                        .atan()
                        .to_degrees();
                    let at = self.projection.to_local(lon, lat)?.map(r2);
                    if (at[0] - p[0]).hypot(at[1] - p[1]) <= r {
                        ensure!(out.len() < 10000, "Source named places bound");
                        let next = strings
                            .checked_add(name.len() + kind.len())
                            .ok_or_else(|| anyhow::anyhow!("country places string invoice"))?;
                        ensure!(
                            (out.len() + 1)
                                .checked_mul(3 * std::mem::size_of::<Place>())
                                .and_then(|n| n.checked_add(next + 512))
                                .is_some_and(|n| n <= output_limit),
                            "country places retained output before allocation"
                        );
                        strings = next;
                        out.push(Place {
                            name: name.to_owned(),
                            kind: kind.to_owned(),
                            at,
                        });
                    }
                }
            }
        }
        Ok(out)
    }
}
