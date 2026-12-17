//! Chosen Source crowd query support. Permanent outside/hole cells are blocked
//! by the caller's cell provider; only indexed geometry can require loading.
use super::{Coverage, Demand, TileId};
use anyhow::{Result, ensure};
impl Coverage {
    /// Keep a real Source consumer's exact CPU query footprint independently
    /// of camera detail and other temporarily held consumer selections.
    /// The caller owns/charges the existing bounded demand Vec.
    pub fn require_source_support(&self, demand: &mut Vec<Demand>, bounds: [[f64; 2]; 2]) -> Result<()> {
        for tile in self.source_support(bounds)? {
            if let Some(row)=demand.iter_mut().find(|row|row.tile==tile) {
                row.cpu_required=true;row.priority=0;
            } else {
                demand.push(Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false});
            }
        }
        Ok(())
    }
    /// Allocation-free, i-major/j-minor, unchanged sixteen-cell chosen envelope.
    /// This does not certify a floor, free cell, or generic Ground readiness.
    pub fn source_support(
        &self,
        bounds: [[f64; 2]; 2],
    ) -> Result<impl Iterator<Item = TileId> + '_> {
        self.indexed_support(bounds, 16)
    }

    /// The responder sight corridor can cross more cells than a local
    /// placement. Charge even absent cells against the caller's work limit.
    pub fn indexed_support(
        &self,
        bounds: [[f64; 2]; 2],
        limit: i64,
    ) -> Result<impl Iterator<Item = TileId> + '_> {
        ensure!((1..=128).contains(&limit), "invalid indexed support limit");
        ensure!(
            bounds.iter().flatten().all(|v| v.is_finite())
                && (0..2).all(|a| bounds[0][a] <= bounds[1][a]),
            "Source chosen support bounds"
        );
        let grid = bounds.map(|p| {
            std::array::from_fn::<_, 2, _>(|a| ((p[a] + self.origin[a]) / self.tile).floor())
        });
        ensure!(
            grid.iter()
                .flatten()
                .all(|v| v.is_finite() && *v >= i64::MIN as f64 && *v < i64::MAX as f64),
            "Source chosen signed support grid"
        );
        let [lo, hi] = grid.map(|p| p.map(|v| v as i64));
        let width = hi[0].checked_sub(lo[0]).and_then(|v| v.checked_add(1));
        let height = hi[1].checked_sub(lo[1]).and_then(|v| v.checked_add(1));
        ensure!(
            width
                .zip(height)
                .and_then(|(w, h)| w.checked_mul(h))
                .is_some_and(|n| (1..=limit).contains(&n)),
            "Source chosen support envelope"
        );
        let coverage=self.country.as_ref().map_or([-self.origin[0],-self.origin[1],self.size[0]-self.origin[0],self.size[1]-self.origin[1]],|c|c.bounds());
        let intersects = (0..2).all(|a| {
            bounds[1][a] >= coverage[a] && bounds[0][a] < coverage[a+2]
        });
        Ok((lo[0]..=hi[0]).flat_map(move |i| {
            (lo[1]..=hi[1]).filter_map(move |j| {
                if !intersects {
                    return None;
                }
                let id = TileId(i32::try_from(i).ok()?, i32::try_from(j).ok()?);
                self.contains_tile(id).then_some(id)
            })
        }))
    }
}
