//! Exact membership for the immutable Source index. Prague's base grid
//! is complete, but small maps, extensions and cutouts can have holes.
use super::{BTreeSet, TileId};

pub(super) enum Membership {
    Full { cols: u32, rows: u32 },
    Indexed(BTreeSet<TileId>),
}

impl Membership {
    pub(super) fn new(cols: u32, rows: u32, ids: impl Iterator<Item = TileId>) -> Self {
        // Count distinct keys, including negative and extended Source tiles.
        // Equal area alone does not exclude a hole and an outlier.
        let keys: BTreeSet<_> = ids.collect();
        if !keys.is_empty()
            && keys.len() as u64 == u64::from(cols) * u64::from(rows)
            && keys.iter().all(|&id| inside(id, cols, rows))
        {
            Self::Full { cols, rows }
        } else {
            Self::Indexed(keys)
        }
    }
    #[inline]
    pub(super) fn contains(&self, id: &TileId) -> bool {
        match self {
            Self::Full { cols, rows } => inside(*id, *cols, *rows),
            Self::Indexed(keys) => keys.contains(id),
        }
    }
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Full { cols, rows } => *cols as usize * *rows as usize,
            Self::Indexed(keys) => keys.len(),
        }
    }
    pub(super) fn heap_bound(&self) -> usize {
        match self {
            Self::Full { .. } => 0,
            Self::Indexed(keys) => keys.len() * 128,
        }
    }
}

fn inside(TileId(x, y): TileId, cols: u32, rows: u32) -> bool {
    x >= 0 && y >= 0 && (x as u32) < cols && (y as u32) < rows
}

#[test]
fn full_grid_requires_every_distinct_key_and_keeps_country_outliers() {
    let a = TileId(0, 0);
    let b = TileId(1, 0);
    let c = TileId(0, 1);
    let d = TileId(1, 1);
    for keys in [
        vec![d, b, a, c],
        vec![a, b, c],
        vec![a, b, c, c],
        vec![a, b, c, TileId(-1, 0)],
        vec![a, b, c, TileId(2, 0)],
        vec![a, b, c, d, TileId(0, 2)],
        vec![],
    ] {
        let grid = Membership::new(2, 2, keys.iter().copied());
        assert_eq!(matches!(grid, Membership::Full { .. }), keys == [d, b, a, c]);
        assert_eq!(grid.len(), keys.iter().collect::<BTreeSet<_>>().len());
        for x in -2..=3 {
            for y in -2..=3 {
                assert_eq!(grid.contains(&TileId(x, y)), keys.contains(&TileId(x, y)));
            }
        }
    }
    let extremes = Membership::new(u32::MAX, u32::MAX, [TileId(-1, -1)].into_iter());
    assert!(extremes.contains(&TileId(-1, -1)));
    assert!(!extremes.contains(&TileId(0, 0)));
}
