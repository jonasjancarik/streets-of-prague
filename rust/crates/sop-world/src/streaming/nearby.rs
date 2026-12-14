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
fn source_distance(tile: f64, origin: [f64; 2], point: [f64; 2], id: TileId) -> f64 {
    let cx = (f64::from(id.0) + 0.5) * tile - origin[0];
    let cy = (f64::from(id.1) + 0.5) * tile - origin[1];
    ((cx - point[0]).hypot(cy - point[1]) - tile * 0.71).max(0.)
}

impl crate::MapIndex {
    /// Compare accepted tickets without allocating a second nearby query.
    pub fn source_tile_order(&self, point: [f64; 2], a: TileId, b: TileId) -> std::cmp::Ordering {
        let d = |id| source_distance(self.tile, self.origin, point, id);
        d(a).total_cmp(&d(b)).then(a.cmp(&b))
    }
}

impl Coverage {
    /// Source TileWorld.picks().keep: semantic tile lifetime, independent of
    /// retained collision/CPU/GPU owners. No allocation, readiness or mutation.
    pub fn source_keeps_tile(&self, id: TileId, point: [f64;2], load_radius: f64) -> Result<bool> {
        ensure!(point.into_iter().all(f64::is_finite)&&load_radius.is_finite()&&load_radius>=0.,"invalid Source tile keep query");
        if !self.contains_tile(id) { return Ok(false); }
        let radius=load_radius+self.tile*0.5;
        let coords=[id.0,id.1];
        for a in 0..2 {
            let lo=((point[a]-radius+self.origin[a])/self.tile).floor();
            let hi=((point[a]+radius+self.origin[a])/self.tile).floor();
            if f64::from(coords[a])<lo || f64::from(coords[a])>hi { return Ok(false); }
        }
        Ok(source_distance(self.tile, self.origin, point, id) <= radius)
    }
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
                let distance = source_distance(self.tile, self.origin, point, id);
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

#[cfg(test)]
mod source_lifetime_tests {
    use super::*;
    #[test]
    fn actual_praha_reset_keep_excludes_physics_only_old_homes(){
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let map=crate::MapIndex::decode(&std::fs::read(public.join("data/praha_now/index.json")).unwrap()).unwrap();let coverage=Coverage::new(&map);
        let old=[TileId(51,59),TileId(51,60),TileId(51,61),TileId(51,62),TileId(52,59),TileId(52,60),TileId(52,61),TileId(52,62),TileId(53,61)];
        // Actual R188 accepted camera and genuine before-reset road position.
        for radius in [250.,300.,400.,500.,700.,1000.]{
            for id in old {assert!(!coverage.source_keeps_tile(id,[3.05,-187.6],radius).unwrap());}
            assert!(coverage.source_keeps_tile(TileId(69,51),[3.05,-187.6],radius).unwrap());
            assert!(coverage.source_keeps_tile(TileId(70,51),[3.05,-187.6],radius).unwrap());
        }
        assert!(coverage.source_keeps_tile(TileId(52,61),[-4191.77747,2247.49827],250.).unwrap(),"accepted old/pending camera remains a real keeper");
        let mut around=NearbyTiles::new(4096).unwrap();
        for point in [[3.05,-187.6],[-4191.77747,2247.49827]]{for radius in [0.,250.,1000.]{
            coverage.around(point,radius+map.tile*0.5,&mut around).unwrap();
            for id in map.tile_ids(){assert_eq!(coverage.source_keeps_tile(id,point,radius).unwrap(),around.entries().iter().any(|(_,t)|*t==id));}
        }}
        assert!(coverage.source_keeps_tile(TileId(69,51),[f64::NAN,0.],250.).is_err());
    }
}
