//! Source busstops.ts busStopZones, using every original line/stop before sign
//! grouping or pavement relocation. No bus body, model, route driver or clock.
use crate::{MapIndex, asset_hash, timetables::buses::Routes};
use anyhow::{Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};

#[derive(Clone, Copy)]
struct Zone {
    cell: [i64; 2],
    point: [f64; 2],
    cos: f64,
    sin: f64,
}
pub struct Zones {
    index: Weak<MapIndex>,
    digest: [u8; 32],
    rows: Vec<Zone>,
}
fn cell(p: [f64; 2]) -> [i64; 2] {
    p.map(|v| (v / 50.).floor() as i64)
}
impl Zones {
    /// Actual optional asset absence (Source main.ts fetch !ok -> lines[]),
    /// supplied only after the current map's bounded source read returns None.
    /// This is distinct from a missing provider or malformed/partial document.
    pub fn absent(index: &Arc<MapIndex>) -> Self {
        Self {
            index: Arc::downgrade(index),
            digest: [0; 32],
            rows: Vec::new(),
        }
    }
    pub fn preparation_bytes(encoded: usize) -> Result<usize> {
        ensure!(
            encoded <= crate::bus_service::READ_LIMIT,
            "parking bus parse read limit"
        );
        let staging = encoded
            .checked_mul(32)
            .and_then(|n| {
                n.checked_add(
                    crate::timetables::buses::MAX_STOPS * size_of::<Zone>() + size_of::<Self>(),
                )
            })
            .ok_or_else(|| anyhow::anyhow!("parking bus source staging overflow"))?;
        Ok(staging)
    }
    /// The caller reads this map's actual bounded buses.json under its cold
    /// CPU permit. Retained zones do not keep the parse or duplicate route bank.
    pub fn prepare(index: &Arc<MapIndex>, bytes: &[u8], available: usize) -> Result<Self> {
        ensure!(
            bytes.len() <= crate::bus_service::READ_LIMIT,
            "parking bus source read bound"
        );
        let staging = Self::preparation_bytes(bytes.len())?;
        ensure!(
            staging <= available,
            "parking bus source actual prepaid parse"
        );
        let routes = Routes::decode(bytes)?;
        let count = routes.lines.iter().map(|l| l.stops.len()).sum::<usize>();
        ensure!(
            count <= crate::timetables::buses::MAX_STOPS,
            "parking complete Source stop count"
        );
        let mut rows = Vec::new();
        rows.try_reserve_exact(count)?;
        for line in &routes.lines {
            for stop in &line.stops {
                let p = line.path.at(stop.along);
                ensure!(
                    [p.x, p.y, p.ang].into_iter().all(f64::is_finite),
                    "parking actual bus stop point"
                );
                let point = [p.x, p.y];
                rows.push(Zone {
                    cell: cell(point),
                    point,
                    cos: p.ang.cos(),
                    sin: p.ang.sin(),
                });
            }
        }
        // Stable cell grouping preserves the Source insertion order in a cell.
        rows.sort_by_key(|r| r.cell);
        let result = Self {
            index: Arc::downgrade(index),
            digest: asset_hash::sha256(bytes),
            rows,
        };
        ensure!(
            routes.retained_bytes() + result.retained_bytes() <= available,
            "parking bus source actual retained/parse overlap"
        );
        Ok(result)
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.index.ptr_eq(&Arc::downgrade(index))
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rows.capacity() * size_of::<Zone>()
    }
    pub fn count(&self) -> usize {
        self.rows.len()
    }
    pub fn forbidden(&self, index: &Arc<MapIndex>, point: [f64; 2]) -> Result<bool> {
        ensure!(
            self.owns(index) && point.into_iter().all(f64::is_finite),
            "parking bus-zone current map owner"
        );
        let [ci, cj] = cell(point);
        for i in ci - 1..=ci + 1 {
            for j in cj - 1..=cj + 1 {
                let first = self.rows.partition_point(|r| r.cell < [i, j]);
                for z in self.rows[first..].iter().take_while(|r| r.cell == [i, j]) {
                    let dx = point[0] - z.point[0];
                    let dy = point[1] - z.point[1];
                    let along = dx * z.cos + dy * z.sin;
                    let side = dx * z.sin - dy * z.cos;
                    if along > -16. && along < 4. && side > 0.5 && side < 12. {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
