//! Source map/geo.ts onPolygons for ground decoration and traffic signs.
//! tiles.ts passes s.standing here. Its separate collision, wire and
//! sign outlines use different ownership and IPR rules.
use crate::{
    TileMetadata,
    bounded::{Polygon, in_polygon},
};
use anyhow::{Result, ensure};

pub(crate) struct Block<'a> {
    rings: &'a Polygon,
    b: [f64; 4],
    cost: usize,
}
impl<'a> Block<'a> {
    pub(crate) fn new(rings: &'a Polygon) -> Self {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for &[x, y] in rings.first().into_iter().flatten() {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        let cost = 1 + rings.len() + rings.iter().map(Vec::len).sum::<usize>();
        Self { rings, b, cost }
    }
}
pub(crate) fn prepare<'a>(
    m: &'a TileMetadata,
    tactile: bool,
    available: usize,
    mut spend: impl FnMut(usize) -> Result<()>,
) -> Result<Vec<Block<'a>>> {
    let polygons = m
        .roads
        .get("road")
        .into_iter()
        .chain(m.roads.get("sett"))
        .chain(m.areas.get("parking").filter(|_| tactile))
        .chain(m.roads.get("trambed").filter(|_| tactile))
        .chain(m.areas.get("water"))
        .flatten()
        .chain(
            m.buildings
                .iter()
                .filter(|b| b.own && b.minh < 3.)
                .map(|b| &b.rings),
        );
    spend(m.buildings.len())?;
    prepare_polygons(polygons, available, spend)
}

/// Bound the complete borrowed input before allocating. Ownership, holes
/// and Source iteration order stay with each recipe.
pub(crate) fn prepare_polygons<'a>(
    polygons: impl Iterator<Item = &'a Polygon> + Clone,
    available: usize,
    mut spend: impl FnMut(usize) -> Result<()>,
) -> Result<Vec<Block<'a>>> {
    let count = polygons.clone().count();
    ensure!(
        count <= available / size_of::<Block>(),
        "ground footprint bytes"
    );
    let mut out = Vec::new();
    out.try_reserve_exact(count)?;
    ensure!(
        out.capacity() <= available / size_of::<Block>(),
        "ground footprint capacity"
    );
    for rings in polygons {
        let block = Block::new(rings);
        spend(block.cost)?;
        out.push(block);
    }
    Ok(out)
}

pub(crate) fn blocked(
    blocks: &[Block<'_>],
    [x, y]: [f64; 2],
    mut spend: impl FnMut(usize) -> Result<()>,
) -> Result<bool> {
    spend(1 + blocks.len())?;
    for Block { rings, b, cost } in blocks {
        if x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] {
            spend(*cost)?;
            if in_polygon(rings, x, y) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_borrowed_outlines_charge_boxes_and_test_holes_only_on_hits() -> Result<()> {
        let square = |a: f64, b: f64| vec![[a,a],[b,a],[b,b],[a,b]];
        let far = vec![square(12., 13.)];
        let last = vec![square(0., 8.), square(2., 4.)];
        let inputs = || std::iter::repeat_n(&far, 5000).chain([&last]);
        let bytes = 5001 * size_of::<Block>();
        assert!(prepare_polygons(inputs(), bytes-1, |_| Ok(())).is_err());
        let index = prepare_polygons(inputs(), bytes, |_| Ok(()))?;
        let mut charges = vec![];
        assert!(!blocked(&index, [3.,3.], |n| {charges.push(n); Ok(())})?);
        assert_eq!(charges, [5002,11]);
        assert!(blocked(&index, [0.,1.], |_| Ok(()))?);
        assert!(!blocked(&index, [8.,1.], |_| Ok(()))?);
        Ok(())
    }

    #[test]
    fn tile_owned_grounded_buildings_and_recipe_specific_exclusions() -> Result<()> {
        let index=crate::MapIndex::decode(br#"{"format":2,"built":"test","area":"fixture","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10}}"#)?;
        let square = |x: i32| serde_json::json!([[[x, 0], [x + 1, 0], [x + 1, 1], [x, 1]]]);
        let raw = serde_json::json!({"i":0,"j":0,"box":[0,0,10,10],
           "roads":{"road":[square(0)],"sett":[square(1)],"trambed":[square(2)]},
           "areas":{"parking":[square(3)],"water":[square(4)]},"solid":[square(5)],
           "buildings":[{"rings":square(6),"own":true,"minh":2.99,"part":true},
              {"rings":square(7),"own":false,"noIpr":true},
              {"rings":square(8),"own":true,"minh":3}]});
        let m = TileMetadata::decode(&serde_json::to_vec(&raw)?, &index, 0, 0)?;
        for tactile in [true, false] {
            let blocks = prepare(&m, tactile, 4096, |_| Ok(()))?;
            for i in 0..10 {
                assert_eq!(
                    blocked(&blocks, [i as f64 + 0.5, 0.5], |_| Ok(()))?,
                    matches!(i, 0 | 1 | 4 | 6) || tactile && matches!(i, 2 | 3),
                    "{i} tactile {tactile}"
                );
            }
            assert!(blocked(&blocks, [0.5, 0.5], |_| anyhow::bail!("cancelled")).is_err());
        }
        assert!(prepare(&m, true, 1, |_| Ok(())).is_err());
        Ok(())
    }
}
