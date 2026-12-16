use super::{Address, Inputs};
use crate::{AssetSource, MapIndex, roads::Street, streaming::TileId};
use anyhow::{Context, Result, ensure};
use serde::{
    Deserialize,
    de::{SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{fmt, mem::size_of, sync::Arc};

/// Same whole-original-neighbor envelope as parking_inputs::neighbors; not a road payload cap.
pub const TILE_INPUT_BYTES: usize = crate::tile_job::physics_budget::METADATA;
pub const INPUT_PHASE_BYTES: usize = 24 * 1024 * 1024;
const RETAINED_BYTES: usize = 8 * 1024 * 1024;
const SCRATCH: usize = 64 * 1024;

#[derive(Deserialize)]
struct Header<'a> {
    i: i32,
    j: i32,
    r#box: [f64; 4],
    #[serde(borrow)]
    drive: &'a RawValue,
    #[serde(borrow)]
    walk: &'a RawValue,
}
// Borrow each row only to count the actual Vec obligation before deserialization.
struct Rows(usize);
impl<'de> Deserialize<'de> for Rows {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Count;
        impl<'de> Visitor<'de> for Count {
            type Value = Rows;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("actual Source road array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Rows, A::Error> {
                let mut n = 0;
                while a.next_element::<&RawValue>()?.is_some() {
                    n += 1;
                }
                Ok(Rows(n))
            }
        }
        d.deserialize_seq(Count)
    }
}
fn capacity(n: usize) -> usize {
    if n == 0 {
        0
    } else {
        n.next_power_of_two().max(4)
    }
}
fn street_bytes(r: &Street) -> usize {
    r.id.capacity()
        + r.hw.capacity()
        + r.pts.capacity() * 16
        + r.name.as_ref().map_or(0, String::capacity)
        + r.u.as_ref().map_or(0, String::capacity)
        + r.v.as_ref().map_or(0, String::capacity)
        + r.levels
            .as_ref()
            .map_or(0, |p| p.capacity() * size_of::<(f64, i32)>())
        + r.deck.as_ref().map_or(0, |p| p.capacity() * 32)
        + r.surface.as_ref().map_or(0, String::capacity)
}
fn retained(addresses: &Vec<Address>, roads: &Vec<Street>) -> usize {
    size_of::<Inputs>()
        + addresses.capacity() * size_of::<Address>()
        + addresses
            .iter()
            .map(|a| a.4.capacity() + a.5.capacity())
            .sum::<usize>()
        + roads.capacity() * size_of::<Street>()
        + roads.iter().map(street_bytes).sum::<usize>()
}
fn admit(peak: &mut usize, bytes: usize) -> Result<()> {
    ensure!(
        bytes <= INPUT_PHASE_BYTES,
        "close bounded label decode/input phase"
    );
    *peak = (*peak).max(bytes);
    Ok(())
}
fn header<'a>(raw: &'a [u8], index: &MapIndex, id: TileId) -> Result<Header<'a>> {
    ensure!(
        raw.len() <= TILE_INPUT_BYTES,
        "close real junction metadata bytes"
    );
    let h: Header<'_> = serde_json::from_slice(raw).context("invalid junction tile JSON")?;
    ensure!(
        h.i == id.0 && h.j == id.1,
        "tile coordinates disagree with requested {}_{}",
        id.0,
        id.1
    );
    for (actual, expected) in h.r#box.iter().zip(
        index
            .tile_bounds(id)
            .context("tile outside authenticated map/country domain")?,
    ) {
        ensure!(
            actual.is_finite() && (actual - expected).abs() < 0.02,
            "tile box disagrees with map origin/scale"
        );
    }
    Ok(h)
}
fn append_roads(
    raw: &[u8],
    index: &MapIndex,
    id: TileId,
    addresses: &Vec<Address>,
    roads: &mut Vec<Street>,
    extra: usize,
    peak: &mut usize,
) -> Result<usize> {
    let h = header(raw, index, id)?;
    let drive: Rows = serde_json::from_str(h.drive.get())?;
    let walk: Rows = serde_json::from_str(h.walk.get())?;
    let payload = h.drive.get().len() + h.walk.get().len();
    // At most old+new Vec storage during doubling (three capacity-equivalents).
    // Street's nested numeric arrays need <16 bytes per encoded byte including
    // reallocation/string scratch; fixed minimum Vec allocations fit SCRATCH.
    let decode =
        3 * (capacity(drive.0) + capacity(walk.0)) * size_of::<Street>() + payload * 16 + SCRATCH;
    let escape = 3 * capacity((roads.len() + drive.0 + walk.0).min(8192)) * size_of::<Street>();
    let mut bytes = retained(addresses, roads);
    admit(peak, extra + bytes + decode + escape)?;
    for rows in [h.drive, h.walk] {
        let next: Vec<Street> = serde_json::from_str(rows.get())?;
        for edge in next {
            if edge.name.as_ref().is_none_or(String::is_empty)
                || edge.bridge
                || edge.tunnel
                || edge.level.is_some_and(|l| l != 0)
                || edge.hw == "steps"
                || roads.iter().any(|e| e.id == edge.id)
            {
                continue;
            }
            ensure!(roads.len() < 8192, "actual junction edge envelope");
            let grow = if roads.len() == roads.capacity() {
                capacity(roads.len() + 1)
            } else {
                roads.capacity()
            };
            bytes += (grow - roads.capacity()) * size_of::<Street>() + street_bytes(&edge);
            ensure!(
                bytes <= RETAINED_BYTES,
                "actual labels retained input envelope"
            );
            if grow > roads.capacity() {
                roads.try_reserve_exact(grow - roads.len())?;
                ensure!(roads.capacity() == grow, "actual junction capacity");
            }
            roads.push(edge);
        }
    }
    Ok(payload)
}
pub(super) async fn fetch(
    source: &impl AssetSource,
    index: &Arc<MapIndex>,
    id: TileId,
    address_bounds: Option<[[f64; 2]; 2]>,
    junctions: bool,
) -> Result<Inputs> {
    #[derive(Deserialize)]
    struct Manifest {
        cell: f64,
        cells: Vec<String>,
    }
    let mut peak = 0;
    let mut hashes = Vec::new();
    let mut addresses = Vec::new();
    let mut roads = Vec::new();
    if let Some([[x, y], [x1, y1]]) = address_bounds {
        ensure!([x,y,x1,y1].into_iter().all(f64::is_finite)
            && x <= x1 && y <= y1, "invalid address bounds");
        let raw = source.read("addresses.json").await?;
        ensure!(raw.len() <= 64 * 1024, "address manifest byte bound");
        admit(&mut peak, raw.capacity() + raw.len() * 32 + SCRATCH)?;
        hashes.extend(crate::asset_hash::sha256(&raw));
        let manifest: Manifest = serde_json::from_slice(&raw)?;
        ensure!(
            manifest.cell.is_finite() && manifest.cell >= 100. && manifest.cells.len() <= 4096,
            "actual address cell envelope"
        );
        drop(raw);
        let manifest_bytes = size_of::<Manifest>()
            + manifest.cells.capacity() * size_of::<String>()
            + manifest.cells.iter().map(String::capacity).sum::<usize>();
        let cells = |a:f64,b:f64| ((a-20.)/manifest.cell).floor() as i32
            ..=((b+20.)/manifest.cell).floor() as i32;
        let xs = cells(x,x1);
        let ys = cells(y,y1);
        // Visit only published cells. Keep Source cx/cy order even on a
        // long wall, without iterating an untrusted coordinate rectangle.
        let mut selected = Vec::new();
        selected.try_reserve_exact(manifest.cells.len())?;
        let manifest_bytes = manifest_bytes + selected.capacity() * size_of::<(i32,i32)>();
        admit(&mut peak, manifest_bytes + hashes.capacity() + SCRATCH)?;
        for key in &manifest.cells {
            let Some((a,b)) = key.split_once('_') else { continue };
            let (Ok(cx),Ok(cy)) = (a.parse::<i32>(),b.parse::<i32>()) else { continue };
            if xs.contains(&cx) && ys.contains(&cy) && *key == format!("{cx}_{cy}") {
                selected.push((cx,cy));
            }
        }
        selected.sort_unstable();
        selected.dedup();
        for (cx, cy) in selected {
            let key = format!("{cx}_{cy}");
            let raw = source.read(&format!("addresses/{key}.json")).await?;
            ensure!(raw.len() <= 512 * 1024, "actual address cell byte bound");
            admit(
                &mut peak,
                retained(&addresses, &roads)
                    + manifest_bytes
                    + hashes.capacity()
                    + raw.capacity()
                    + raw.len() * 32
                    + SCRATCH,
            )?;
            hashes.extend(crate::asset_hash::sha256(&raw));
            let next: Vec<Address> = serde_json::from_slice(&raw)?;
            ensure!(
                addresses.len() + next.len() <= 32768,
                "actual address row envelope"
            );
            let next_bytes = next.capacity() * size_of::<Address>()
                + next
                    .iter()
                    .map(|a| a.4.capacity() + a.5.capacity())
                    .sum::<usize>();
            admit(
                &mut peak,
                retained(&addresses, &roads)
                    + manifest_bytes
                    + hashes.capacity()
                    + raw.capacity()
                    + next_bytes
                    + 3 * capacity(addresses.len() + next.len()) * size_of::<Address>(),
            )?;
            addresses.extend(next);
            ensure!(
                retained(&addresses, &roads) <= RETAINED_BYTES,
                "actual labels retained input envelope"
            );
        }
    }
    let mut tile_json_bytes = 0;
    let mut road_json_bytes = 0;
    for tile in junctions.then(||index.local_tile_ids(id)).into_iter().flatten() {
        if (i64::from(tile.0) - i64::from(id.0)).abs() > 1
            || (i64::from(tile.1) - i64::from(id.1)).abs() > 1
        {
            continue;
        }
        let raw = source
            .read(&format!("tiles/{}_{}.json", tile.0, tile.1))
            .await?;
        ensure!(
            raw.len() <= TILE_INPUT_BYTES,
            "close real junction metadata bytes"
        );
        let extra = hashes.capacity() + raw.capacity();
        road_json_bytes +=
            append_roads(&raw, index, tile, &addresses, &mut roads, extra, &mut peak)?;
        tile_json_bytes += raw.len();
        hashes.extend(crate::asset_hash::sha256(&raw));
    }
    let bytes = retained(&addresses, &roads);
    ensure!(
        bytes <= RETAINED_BYTES,
        "actual labels retained input envelope"
    );
    ensure!(
        addresses
            .iter()
            .all(|a| [a.0, a.1, a.2, a.3].into_iter().all(f64::is_finite)
                && a.4.len() <= 32
                && a.5.len() <= 32),
        "address actual data validity"
    );
    admit(&mut peak, bytes + hashes.capacity() + (addresses.len() * size_of::<usize>())
        .max(roads.len() * size_of::<([i32;2],usize)>()) + SCRATCH)?;
    Ok(Inputs {
        addresses,
        roads,
        bytes,
        peak_bytes: peak,
        tile_json_bytes,
        road_json_bytes,
        digest: crate::asset_hash::sha256(&hashes),
    })
}

#[cfg(test)]
mod tests;
