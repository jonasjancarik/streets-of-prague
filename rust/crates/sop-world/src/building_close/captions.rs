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
struct District {
    raw: Vec<u8>,
    rows: Vec<Row>,
}
/// The last district file, decoded: every wall with a door asks for the same one.
fn districts(raw: Vec<u8>) -> Result<std::sync::Arc<District>> {
    static LAST: std::sync::Mutex<Option<std::sync::Arc<District>>> = std::sync::Mutex::new(None);
    if let Some(last) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && last.raw == raw
    {
        return Ok(last.clone());
    }
    #[derive(serde::Deserialize)]
    struct File {
        districts: Vec<Row>,
    }
    let file: File = serde_json::from_slice(&raw)?;
    let made = std::sync::Arc::new(District { raw, rows: file.districts });
    validate(&made.rows)?;
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(made.clone());
    Ok(made)
}
fn boroughs() -> &'static Vec<Row> {
    static ROWS: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_slice(include_bytes!("../../../../assets/frontage-boroughs-v1.json"))
            .expect("Prague borough outlines")
    })
}
/// A missing Source district file produces no street plates, matching Source, and house plates
/// with the number alone. Unresolved offers are not labels.
pub async fn resolve(
    source: &impl AssetSource,
    index: &MapIndex,
    geometry: &CompleteFacade,
    labels: &mut labels::Resolved,
) -> Result<(usize, usize)> {
    if labels.streets.is_empty() && labels.houses.iter().all(|h| h.cp.is_empty()) {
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
    let districts = districts(raw)?;
    let boroughs = boroughs();
    let bytes = validate(&districts.rows)? + districts.raw.len() + validate(boroughs)? + BOROUGH_BYTES;
    let size = |rows: &[Row]| rows.iter().flat_map(|r| &r.rings).map(|r| r.len() / 2).sum::<usize>();
    ensure!(
        (labels.streets.len() + labels.houses.len()) * (size(&districts.rows) + size(boroughs)) <= WORK,
        "Source caption work admission"
    );
    let projection = index.projection()?;
    let mut work = 0;
    let mut place = |[x, _, z]: [f64; 3]| -> Option<(String, Option<usize>)> {
        let mut find = |rows: &[Row], x: f64, y: f64| {
            rows.iter().position(|row| {
                work += row.rings.iter().map(|r| r.len() / 2).sum::<usize>();
                inside(row, x, y)
            })
        };
        let district = &districts.rows[find(&districts.rows, x, -z)?];
        if district.name.is_empty() {
            return None;
        }
        let [lon, lat] = projection.to_lon_lat(x, -z).ok()?;
        Some((district.name.clone(), find(boroughs, lon, lat).map(|i| i + 1)))
    };
    labels.streets.retain_mut(|offer| {
        let Some((district, number)) = place(geometry.plate_mounts()[offer.mount].map(f64::from)) else {
            return false;
        };
        offer.caption = Some(match number {
            None => district,
            Some(n) => format!("{district} – Praha {n}"),
        });
        true
    });
    for house in labels.houses.iter_mut().filter(|h| !h.cp.is_empty()) {
        if let Some((district, number)) = place(geometry.door_plates()[house.mount].map(f64::from)) {
            house.quarter = std::iter::once(district).chain(number.map(|n| format!("Praha {n}"))).collect();
        }
    }
    ensure!(
        work <= WORK && bytes <= 8 * 1024 * 1024,
        "Source whole caption budget"
    );
    Ok((bytes, work))
}
