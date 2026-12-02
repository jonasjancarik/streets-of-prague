//! Immutable real lamps.bin.gz survey. Original row identities and Source100m
//! cell order survive indexing. Generated fill, posts and collision are separate.
use crate::{MapIndex, asset_hash::sha256};
#[cfg(test)]
use anyhow::Context;
use anyhow::{Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use std::{
    io::Read,
    mem::size_of,
    sync::{Arc, Weak},
};
pub const MAX_ENCODED: usize = 2 * 1024 * 1024;
pub const MAX_ROWS: usize = 262144;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
const MAX_WORK: u64 = 20_000_000;
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub id: u32,
    pub point: [f64; 2],
    pub kind: u8,
}
#[derive(Clone, Copy)]
struct Entry {
    cell: i64,
    row: u32,
}
pub struct Source {
    index: Weak<MapIndex>,
    rows: Vec<Row>,
    cells: Vec<Entry>,
    hash: [u8; 32],
    work: u64,
    preparation: usize,
    bytes: usize,
    budget: GraphBudget,
    _charge: GraphMemory,
}
fn cell(x: f64, y: f64) -> i64 {
    ((x / 100.).floor() as i64 + 2048) * 4096 + (y / 100.).floor() as i64 + 2048
}
impl Source {
    pub fn decode(index: &Arc<MapIndex>, encoded: &[u8], budget: &GraphBudget) -> Result<Self> {
        ensure!(encoded.len() <= MAX_ENCODED, "lamp survey encoded cap");
        let mut decoder = flate2::read::GzDecoder::new(encoded);
        let mut header = [0; 4];
        decoder.read_exact(&mut header)?;
        let n = u32::from_le_bytes(header) as usize;
        ensure!(n <= MAX_ROWS, "lamp survey row cap");
        let raw_len = 4 + n * 9;
        let bytes = size_of::<Self>()
            + 32
            + size_of::<MapIndex>()
            + 16
            + n * (size_of::<Row>() + size_of::<Entry>());
        let preparation = encoded.len() + raw_len + 1 + bytes + 65536;
        ensure!(
            preparation <= PREPARATION_BYTES,
            "lamp survey decode/sort overlap"
        );
        let charge = budget.reserve_memory(bytes)?;
        let mut raw = Vec::new();
        raw.try_reserve_exact(raw_len + 1)?;
        raw.extend(header);
        decoder
            .take((raw_len - 4 + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(raw.len() == raw_len, "lamp survey exact complete layout");
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        rows.try_reserve_exact(n)?;
        cells.try_reserve_exact(n)?;
        ensure!(
            rows.capacity() == n && cells.capacity() == n,
            "lamp reserved exact capacities"
        );
        for id in 0..n {
            let at = 4 + id * 8;
            let x = f32::from_le_bytes(raw[at..at + 4].try_into()?) as f64;
            let y = f32::from_le_bytes(raw[at + 4..at + 8].try_into()?) as f64;
            let kind = raw[4 + n * 8 + id];
            ensure!(
                [x, y]
                    .into_iter()
                    .all(|v| v.is_finite() && v.abs() < 200000.)
                    && kind <= 9,
                "lamp actual survey coordinates/kind"
            );
            rows.push(Row {
                id: id as u32,
                point: [x, y],
                kind: if kind == 9 { 7 } else { kind },
            });
            cells.push(Entry {
                cell: cell(x, y),
                row: id as u32,
            });
        }
        let comparisons = std::cell::Cell::new(0u64);
        cells.sort_unstable_by(|a, b| {
            comparisons.set(comparisons.get() + 1);
            (a.cell, a.row).cmp(&(b.cell, b.row))
        });
        let work = n as u64 * 12 + comparisons.get();
        ensure!(work <= MAX_WORK, "lamp survey indexed work cap");
        Ok(Self {
            index: Arc::downgrade(index),
            rows,
            cells,
            hash: sha256(encoded),
            work,
            preparation,
            bytes,
            budget: budget.clone(),
            _charge: charge,
        })
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.index.strong_count() > 0 && self.index.ptr_eq(&Arc::downgrade(index))
    }
    pub fn uses_budget(&self, budget: &GraphBudget) -> bool {
        self.budget.same_owner(budget)
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn preparation_bytes(&self) -> usize {
        self.preparation
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Source cx-then-cy, original row order within each cell, strict square
    /// bounds. Caller uses the genuine Source near cap5600; no allocation.
    pub fn near(
        &self,
        point: [f64; 2],
        radius: f64,
        limit: usize,
        mut put: impl FnMut(Row),
    ) -> Result<usize> {
        ensure!(
            point.into_iter().all(f64::is_finite)
                && radius.is_finite()
                && radius > 0.
                && radius <= 3000.
                && limit <= 5600,
            "lamp actual gather bounds"
        );
        ensure!(self.index.strong_count() > 0, "lamp retired map source");
        let lo = point.map(|v| ((v - radius) / 100.).floor() as i64);
        let hi = point.map(|v| ((v + radius) / 100.).floor() as i64);
        ensure!(
            (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1) <= 4096,
            "lamp gather cell bound"
        );
        let mut count = 0;
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                let key = (x + 2048) * 4096 + y + 2048;
                let first = self.cells.partition_point(|e| e.cell < key);
                for entry in self.cells[first..].iter().take_while(|e| e.cell == key) {
                    let row = self.rows[entry.row as usize];
                    if (row.point[0] - point[0]).abs() < radius
                        && (row.point[1] - point[1]).abs() < radius
                    {
                        if count == limit {
                            return Ok(count);
                        }
                        put(row);
                        count += 1;
                    }
                }
            }
        }
        Ok(count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "actual local Ujezd lamp survey/order/owner retirement; no game/GPU"]
    fn actual_survey_order_and_shared_retirement() -> Result<()> {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data/ujezd_now");
        let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
        let raw = std::fs::read(root.join("lamps.bin.gz"))?;
        let budget = GraphBudget::new(Default::default());
        let before = budget.usage().bytes;
        let source = Source::decode(&index, &raw, &budget)?;
        assert_eq!(source.rows().len(), 1302);
        assert_eq!(budget.usage().bytes, before + source.retained_bytes());
        let mut near = Vec::new();
        let count = source.near([2.7, -184.], 50., 5600, |r| near.push(r))?;
        assert!(count > 0);
        let r = near
            .iter()
            .find(|r| r.id == 1085)
            .context("actual close Home lamp")?;
        assert_eq!(r.kind, 0);
        assert!((r.point[0] + 4.874392032623291).abs() < 1e-12);
        let other = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
        assert!(!source.owns(&other));
        assert!(source.owns(&index));
        drop(index);
        assert!(source.near([0., 0.], 50., 5600, |_| {}).is_err());
        drop(source);
        assert_eq!(budget.usage().bytes, before);
        let mut bad = raw;
        bad.truncate(bad.len() - 1);
        assert!(Source::decode(&other, &bad, &budget).is_err());
        assert_eq!(budget.usage().bytes, before);
        Ok(())
    }
}
