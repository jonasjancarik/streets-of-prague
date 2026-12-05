//! Source TileWorld.around ordering, independent of asynchronous tile completion.
use super::{Coverage, TileId};
use anyhow::{Result, ensure};

/// Reusable caller-owned query storage. Entries preserve tile duplicates only
/// through their later graph receipts; there is one entry per available tile.
pub struct NearbyTiles {
    entries: Vec<(f64, TileId)>,
    limit: usize,
}
impl NearbyTiles {
    pub fn new(capacity: usize) -> Result<Self> {
        ensure!(
            (1..=4096).contains(&capacity),
            "nearby tile budget out of range"
        );
        let mut entries = Vec::new();
        entries.try_reserve_exact(capacity)?;
        Ok(Self {
            entries,
            limit: capacity,
        })
    }
    pub fn entries(&self) -> &[(f64, TileId)] {
        &self.entries
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.entries.capacity() * std::mem::size_of::<(f64, TileId)>()
    }
    /// What `new(capacity)` retains, for owners that pay before allocating.
    pub fn retained_bytes_bound(capacity: usize) -> Result<usize> {
        ensure!(
            (1..=4096).contains(&capacity),
            "nearby tile budget out of range"
        );
        capacity
            .checked_mul(std::mem::size_of::<(f64, TileId)>())
            .and_then(|n| n.checked_add(std::mem::size_of::<Self>()))
            .ok_or_else(|| anyhow::anyhow!("nearby tile invoice overflow"))
    }
}
impl Coverage {
    /// This host's available map tiles, with no country-provider substitution.
    /// Source nearest-first sort is stable: equal distances retain i-major,
    /// j-minor enumeration. No residency filter, deduplication, or graph-order
    /// substitution is permitted. Missing receipts are the consumer's readiness
    /// error, not proof of empty streets.
    pub fn around(&self, point: [f64; 2], radius: f64, out: &mut NearbyTiles) -> Result<()> {
        out.entries.clear();
        ensure!(
            point.iter().all(|v| v.is_finite()) && radius.is_finite() && radius >= 0.,
            "invalid nearby tile query"
        );
        let lo = [
            ((point[0] - radius + self.origin[0]) / self.tile).floor(),
            ((point[1] - radius + self.origin[1]) / self.tile).floor(),
        ];
        let hi = [
            ((point[0] + radius + self.origin[0]) / self.tile).floor(),
            ((point[1] + radius + self.origin[1]) / self.tile).floor(),
        ];
        // Bound work before integer conversion or enumeration, including queries
        // mostly outside the map. Neither failure nor a large radius truncates.
        let spans = [hi[0] - lo[0] + 1., hi[1] - lo[1] + 1.];
        ensure!(
            lo.iter()
                .chain(&hi)
                .all(|v| v.is_finite() && v.abs() <= (1u64 << 53) as f64)
                && spans.iter().all(|v| *v >= 1.)
                && spans[0] * spans[1] <= out.limit as f64,
            "nearby tile query exceeds work budget"
        );
        for i in lo[0] as i64..=hi[0] as i64 {
            for j in lo[1] as i64..=hi[1] as i64 {
                if i < i64::from(i32::MIN) || j < i64::from(i32::MIN) || i > i64::from(i32::MAX) || j > i64::from(i32::MAX) {
                    continue;
                }
                let id = TileId(i as i32, j as i32);
                if !self.contains_tile(id) {
                    continue;
                }
                let cx = (i as f64 + 0.5) * self.tile - self.origin[0];
                let cy = (j as f64 + 0.5) * self.tile - self.origin[1];
                let distance = ((cx - point[0]).hypot(cy - point[1]) - self.tile * 0.71).max(0.);
                if distance <= radius {
                    out.entries.push((distance, id));
                }
            }
        }
        // Explicit tie key reproduces stable source sorting without stable-sort
        // scratch allocation. Geometry iteration never depends on worker order.
        out.entries
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        Ok(())
    }
}
