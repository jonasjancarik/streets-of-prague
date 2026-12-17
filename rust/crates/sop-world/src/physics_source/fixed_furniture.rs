//! Permanent mapped furniture in the tile's existing Rapier barrier cook.
//! The footprint is the Source FURNITURE_SIZE rectangle, without the
//! half-metre occupancy grid's quantization or pedestrian padding.
use super::{Collector, Coverage, Error, Kind, Provenance, Result, Role};
use crate::native_bins::{MappedInstance, Receipt};

// CCW as seen from outside in east, north, up. The top four corners
// have the same ordering as the bottom four.
const FACES: [[usize; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];

fn corners(p: &MappedInstance) -> Option<[[f64; 3]; 8]> {
    let span = p.fixed_span()?;
    let [x, y, z, angle] = p.spot;
    let [hx, hy] = p.size;
    let (s, c) = angle.sin_cos();
    Some(std::array::from_fn(|i| {
        let u = if matches!(i % 4, 1 | 2) { hx } else { -hx };
        let v = if i % 4 >= 2 { hy } else { -hy };
        [x + c * u - s * v, y + s * u + c * v, z - 0.04 + span[i / 4]]
    }))
}
impl Collector<'_> {
    pub(crate) fn fixed_furniture(&mut self, receipt: &Receipt) -> Result<()> {
        if self.tile != receipt.tile()
            || self.source_digest != receipt.source_digest()
            || !std::sync::Arc::ptr_eq(&self.index, &receipt.world().index)
        {
            return Err(Error::Identity);
        }
        let mut solids = receipt.mapped().iter().filter_map(corners).peekable();
        if solids.peek().is_none() {
            return Ok(());
        }
        // Never complete a failed or missing wall/fence producer by adding
        // another contributor. Reuse its capacity and per-face validation.
        let slot = Kind::Barrier as usize;
        let meta = &receipt.world().tiles[0].metadata;
        if self.coverage[slot] == Coverage::Missing
            || (self.coverage[slot] == Coverage::SourceAbsent
                && (!meta.walls.is_empty() || !meta.fences.is_empty()))
        {
            return Err(Error::Missing(Kind::Barrier));
        }
        self.coverage[slot] = Coverage::Missing;
        for points in solids {
            for face in FACES {
                self.triangle(
                    Kind::Barrier,
                    Provenance::FixedFurniture,
                    0,
                    Role::Solid,
                    face.map(|i| points[i]),
                )?;
            }
        }
        self.complete(Kind::Barrier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture_placement::Kind as Item;
    #[test]
    fn permanent_items_only_follow_yaw_and_model_height() {
        for kind in [
            Item::WallPostBox,
            Item::DrinkingFountain,
            Item::AdvertisingColumn,
            Item::TreeGrate,
            Item::Stolperstein,
            Item::PostBox,
            Item::Bench,
            Item::Bin,
        ] {
            let item = MappedInstance {
                row: 7,
                size:kind.size(),
                kind,
                matrix: [0.; 16],
                spot: [14., -3., 5., std::f64::consts::FRAC_PI_2],
            };
            let Some(p) = corners(&item) else {
                assert!(kind.flat() || kind.knockable());
                continue;
            };
            assert!(!kind.flat() && !kind.knockable());
            let [hx, hy] = kind.size();
            assert!((p[0][0] - 14. - hy).abs() < 1e-10 && (p[0][1] + 3. + hx).abs() < 1e-10);
            assert!(p[4][2] > p[0][2]);
            assert_eq!(p[0][2] > 5., kind == Item::WallPostBox);
            let mut edges = [[0; 8]; 8];
            for [a, b, c] in FACES {
                edges[a][b] += 1;
                edges[b][c] += 1;
                edges[c][a] += 1;
            }
            for (i, row) in edges.iter().enumerate() {
                for (j, n) in row.iter().enumerate() {
                    assert_eq!(*n, edges[j][i]);
                    assert!(*n <= 1);
                }
            }
        }
    }
}
