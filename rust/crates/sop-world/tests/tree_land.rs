use serde::Deserialize;
use sop_world::tree_land::{self, Input};
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    width: usize,
    height: usize,
    land: Vec<u8>,
    young: Option<Vec<u8>>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn same(a: &[u8], b: &[u8], width: usize, name: &str) {
    assert_eq!(a.len(), b.len(), "{name}");
    let errors = a
        .iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(8)
        .map(|(i, (a, b))| (i % width, i / width, a, b))
        .collect::<Vec<_>>();
    assert!(errors.is_empty(), "{name}: {errors:?}");
}
#[test]
fn complete_actual_source_tree_land_and_young_rasters() {
    let bytes =
        sop_world::unpack(include_bytes!("../../../tests/fixtures/tree-land.json.gz")).unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let r = tree_land::prepare(&c.input).unwrap_or_else(|e| panic!("{}: {e:#}", c.name));
        assert_eq!([r.land.width, r.land.height], [c.width, c.height]);
        same(&r.land.red, &c.land, c.width, &c.name);
        assert_eq!(r.young.is_some(), c.young.is_some());
        if let (Some(a), Some(b)) = (&r.young, &c.young) {
            same(&a.red, b, c.width, &format!("{}: young", c.name));
        }
        assert_eq!(r.raster().unwrap().dimensions(), [c.width, c.height]);
        assert!(r.work <= 100_000_000);
        assert!(r.retained_bytes() <= 128 * 1024 * 1024);
    }
}
#[test]
fn full_source_instance_fixture_uses_the_same_complete_land_producer() {
    #[derive(Deserialize)]
    struct Grid {
        width: usize,
        height: usize,
        cells: Vec<u8>,
    }
    #[derive(Deserialize)]
    struct InstanceCase {
        name: String,
        land_input: Input,
        grids: Vec<Grid>,
    }
    #[derive(Deserialize)]
    struct Instances {
        cases: Vec<InstanceCase>,
    }
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/tree-instances.json.gz"
    ))
    .unwrap();
    let f: Instances = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let r = tree_land::prepare(&c.land_input).unwrap_or_else(|e| panic!("{}: {e:#}", c.name));
        assert_eq!(c.grids.len(), if r.young.is_some() { 2 } else { 1 });
        for (a, b) in std::iter::once(&r.land).chain(r.young.iter()).zip(c.grids) {
            assert_eq!([a.width, a.height], [b.width, b.height]);
            same(&a.red, &b.cells, b.width, &c.name);
        }
    }
}
#[test]
fn invalid_geometry_and_unbounded_collections_are_rejected_before_raster_publication() {
    let make = || Input {
        size: [16., 16.],
        origin: [0., 0.],
        areas: Default::default(),
        roads: vec![],
        buildings: vec![],
        walls: vec![],
    };
    let mut input = make();
    input.size[0] = f64::NAN;
    assert!(tree_land::prepare(&input).is_err());
    let mut input = make();
    input.walls.push(tree_land::Wall {
        pts: vec![[f64::INFINITY, 0.]],
    });
    assert!(tree_land::prepare(&input).is_err());
    let mut input = make();
    input.roads = (0..129).map(|i| (i.to_string(), vec![])).collect();
    assert!(tree_land::prepare(&input).is_err());
    let input = make();
    let r = tree_land::prepare(&input).unwrap();
    assert!(r.land.red.iter().all(|v| *v == 2));
    assert!(r.young.is_none());
}
