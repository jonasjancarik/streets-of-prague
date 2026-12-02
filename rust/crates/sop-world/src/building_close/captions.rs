//! Actual Source cadastral district and Prague borough caption, cold and bounded.
use super::*;
use crate::{AssetSource, building_stone::CompleteFacade};
// Source JSON calls this field `box`.
#[derive(serde::Deserialize)]
struct Row {
    #[serde(default)]
    name: String,
    #[serde(rename = "box")]
    bounds: [f64; 4],
    rings: Vec<Vec<f64>>,
}
pub const BOROUGH_BYTES: usize =
    include_bytes!("../../../../assets/frontage-boroughs-v1.json").len();
fn inside(row: &Row, x: f64, y: f64) -> bool {
    let [a, b, c, d] = row.bounds;
    if x < a || x > c || y < b || y > d {
        return false;
    }
    let mut odd = false;
    for r in &row.rings {
        let mut j = r.len() - 2;
        for i in (0..r.len()).step_by(2) {
            if (r[i + 1] > y) != (r[j + 1] > y)
                && x < r[j] + (y - r[j + 1]) / (r[i + 1] - r[j + 1]) * (r[i] - r[j])
            {
                odd = !odd;
            }
            j = i;
        }
    }
    odd
}
fn validate(rows: &Vec<Row>) -> Result<usize> {
    ensure!(rows.len() <= 1024, "Source district rows");
    let mut points = 0;
    let mut bytes = rows.capacity() * size_of::<Row>();
    for row in rows {
        ensure!(
            row.name.len() <= 160 && row.bounds.iter().all(|n| n.is_finite()),
            "Source district header"
        );
        bytes += row.name.capacity() + row.rings.capacity() * size_of::<Vec<f64>>();
        for ring in &row.rings {
            ensure!(
                ring.len() >= 6
                    && ring.len().is_multiple_of(2)
                    && ring.iter().all(|n| n.is_finite()),
                "Source district ring"
            );
            points += ring.len() / 2;
            bytes += ring.capacity() * 8;
        }
    }
    ensure!(
        points <= 100000 && bytes <= 4 * 1024 * 1024,
        "Source district decode/work envelope"
    );
    Ok(bytes)
}
/// A missing Source district file produces no street plates, matching Source.
/// Positive offers retain their actual caption; unresolved offers are not labels.
pub async fn resolve(
    source: &impl AssetSource,
    index: &MapIndex,
    geometry: &CompleteFacade,
    labels: &mut labels::Resolved,
) -> Result<(usize, usize)> {
    if labels.streets.is_empty() {
        return Ok((0, 0));
    }
    let Some(raw) = source.read_optional("districts.json").await? else {
        labels.streets.clear();
        return Ok((0, 0));
    };
    ensure!(
        raw.len() <= 1024 * 1024,
        "Source district encoded byte envelope"
    );
    #[derive(serde::Deserialize)]
    struct File {
        districts: Vec<Row>,
    }
    let districts: File = serde_json::from_slice(&raw)?;
    let mut bytes = validate(&districts.districts)? + raw.len();
    let boroughs: Vec<Row> = serde_json::from_slice(include_bytes!(
        "../../../../assets/frontage-boroughs-v1.json"
    ))?;
    bytes += validate(&boroughs)? + BOROUGH_BYTES;
    ensure!(
        labels.streets.len()
            * (districts
                .districts
                .iter()
                .chain(&boroughs)
                .map(|r| r.rings.iter().map(|r| r.len() / 2).sum::<usize>())
                .sum::<usize>())
            <= WORK,
        "Source caption work admission"
    );
    let projection = index.projection()?;
    let mut work = 0;
    labels.streets.retain_mut(|offer| {
        let [x, _, z] = geometry.plate_mounts()[offer.mount].map(f64::from);
        let district = districts.districts.iter().find(|row| {
            work += row.rings.iter().map(|r| r.len() / 2).sum::<usize>();
            inside(row, x, -z)
        });
        let Some(district) = district else {
            return false;
        };
        if district.name.is_empty() {
            return false;
        }
        let Ok([lon, lat]) = projection.to_lon_lat(x, -z) else {
            return false;
        };
        let number = boroughs
            .iter()
            .position(|row| {
                work += row.rings.iter().map(|r| r.len() / 2).sum::<usize>();
                inside(row, lon, lat)
            })
            .map(|i| i + 1);
        offer.caption = Some(number.map_or_else(
            || district.name.clone(),
            |n| format!("{} – Praha {n}", district.name),
        ));
        true
    });
    ensure!(
        work <= WORK && bytes <= 8 * 1024 * 1024,
        "Source whole caption budget"
    );
    Ok((bytes, work))
}
