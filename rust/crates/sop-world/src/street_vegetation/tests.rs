use super::*;
struct Floor {
    missing: bool,
    first: Option<[f64; 2]>,
}
impl Ground for Floor {
    fn grass(&mut self, p: [f64; 2]) -> anyhow::Result<bool> {
        if self.first.is_none() {
            self.first = Some(p);
        }
        Ok(true)
    }
    fn open(&mut self, _: [f64; 2]) -> anyhow::Result<bool> {
        Ok(true)
    }
    fn height(&mut self, p: [f64; 2]) -> anyhow::Result<Option<f64>> {
        if self.missing {
            self.missing = false;
            anyhow::bail!("indexed floor still pending");
        }
        Ok(Some(p[0] * 0.001 + p[1] * 0.001))
    }
}
#[test]
fn unknown_grass_attempt_retains_exact_cosmetic_stream_and_full_source_cards() {
    let mut held = grass::Builder::new(grass::Cell(-1, 2)).unwrap();
    let mut a = Floor {
        missing: true,
        first: None,
    };
    assert!(held.step(&mut a, 32).is_err());
    a.first = None;
    while !held.step(&mut a, 32).unwrap() {}
    let resumed = held.finish().unwrap();
    let mut direct = grass::Builder::new(grass::Cell(-1, 2)).unwrap();
    let mut b = Floor {
        missing: false,
        first: None,
    };
    while !direct.step(&mut b, 32).unwrap() {}
    let direct = direct.finish().unwrap();
    assert_eq!(resumed.cards.len() * 4, grass::VERTICES);
    assert_eq!(resumed.cards.len() * 6, grass::INDICES);
    let a_vertices: Vec<_> = resumed.cards.iter().flat_map(|c| c.vertices()).collect();
    let b_vertices: Vec<_> = direct.cards.iter().flat_map(|c| c.vertices()).collect();
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&a_vertices),
        bytemuck::cast_slice::<_, u8>(&b_vertices)
    );
    assert_eq!(grass::RECIPE_BYTES, 112608);
    // Pinned e0af0444 lawnCell(-1,2), all grass, rise .001 in each axis.
    let ranks: Vec<_> = direct.cards.iter().map(|c| c.blade[1]).collect();
    assert_eq!(
        [0., 12., 20., 28., 30.].map(|d| grass::elements(d, &ranks)),
        [7344, 5010, 3444, 1452, 0]
    );
    assert_eq!(a_vertices[0].lie, [0.001, 0.001]);
    assert_eq!(a_vertices[0].uv, [0.82534087, 0.100306235]);
    assert_eq!(a.first, b.first);
    assert_eq!(grass::GEOMETRY_BYTES, 269280);
}
/// A lawn with a wall through it.
struct Walled(f64);
impl Ground for Walled {
    fn grass(&mut self, _: [f64; 2]) -> anyhow::Result<bool> {
        Ok(true)
    }
    fn open(&mut self, _: [f64; 2]) -> anyhow::Result<bool> {
        Ok(true)
    }
    fn height(&mut self, _: [f64; 2]) -> anyhow::Result<Option<f64>> {
        Ok(Some(1.))
    }
    fn walls(&mut self, _: grass::Cell, out: &mut Vec<grass::Wall>) -> anyhow::Result<()> {
        out.push(grass::Wall { a: [-9., 3.], b: [9., 3.], half: self.0 });
        Ok(())
    }
}
#[test]
fn no_blade_sticks_out_of_a_wall() {
    let cards = |half: f64| {
        let mut b = grass::Builder::new(grass::Cell(0, 0)).unwrap();
        while !b.step(&mut Walled(half), 32).unwrap() {}
        b.finish().unwrap().cards
    };
    let north = |c: &grass::Card| c.corners.map(|k| -f64::from(c.centre[2] + k[2]) - 3.);
    // One end on either side of the middle, or a tip out of the face.
    let inside = |cards: &[grass::Card], half: f64| cards.iter().filter(|c| north(c).iter().any(|d| d.abs() < half)).count();
    let (all, left) = (cards(-1.), cards(0.15));
    assert!(inside(&all, 0.15) > 50 && inside(&left, 0.15) == 0);
    assert_eq!(left.len(), all.len() - inside(&all, 0.16));
    assert!(left.is_sorted_by(|a, b| a.blade[1] <= b.blade[1]));
}
#[test]
fn authentic_litter_fans_retry_unknown_floor_without_changing_leaf_identity() {
    let tree = litter::Tree {
        point: [0., 0.],
        radius: 7.,
        seed: 8123,
        distance: 0.,
    };
    let mut held = litter::Builder::new(vec![tree], [0., 0.]).unwrap();
    let mut a = Floor {
        missing: true,
        first: None,
    };
    assert!(held.step(&mut a, 24).is_err());
    while !held.step(&mut a, 24).unwrap() {}
    let held = held.finish().unwrap();
    let mut direct = litter::Builder::new(vec![tree], [0., 0.]).unwrap();
    let mut b = Floor {
        missing: false,
        first: None,
    };
    while !direct.step(&mut b, 24).unwrap() {}
    let direct = direct.finish().unwrap();
    assert_eq!(held.leaves(), 935);
    let a_vertices: Vec<_> = held.records.iter().flat_map(|c| c.vertices()).collect();
    let b_vertices: Vec<_> = direct.records.iter().flat_map(|c| c.vertices()).collect();
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&a_vertices),
        bytemuck::cast_slice::<_, u8>(&b_vertices)
    );
    assert_eq!(litter::RECIPE_BYTES, 806400);
    assert!(
        a_vertices
            .iter()
            .all(|v| v.normal.iter().all(|n| n.is_finite()))
    );
    let index = litter::indices().unwrap();
    assert_eq!(index.len(), litter::INDICES);
    assert_eq!(index.iter().copied().max(), Some(64799));
    assert_eq!(litter::VERTEX_BYTES, 4147200);
    assert_eq!(litter::INDEX_BYTES, 367200);
}
