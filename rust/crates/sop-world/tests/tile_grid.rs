use serde::Deserialize;
use sop_world::{
    steps::Edge,
    tile_grid::{self, PaintInput},
};
#[derive(Deserialize)]
struct Case {
    name: String,
    input: PaintInput,
    width: usize,
    height: usize,
    red: Vec<u8>,
    cells: Vec<u8>,
    edges: Vec<Edge>,
    seeds: Vec<[Option<f64>; 2]>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
fn same(a: &[u8], b: &[u8], w: usize, context: &str) {
    assert_eq!(a.len(), b.len(), "{context}");
    let errors = a
        .iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(8)
        .map(|(i, (&a, &b))| (i % w, i / w, a, b))
        .collect::<Vec<_>>();
    assert!(
        errors.is_empty(),
        "{context}: first pixel differences {errors:?}"
    );
}
#[test]
fn complete_actual_source_tile_grid_raw_paint_and_final_cells() {
    let bytes =
        sop_world::unpack(include_bytes!("../../../tests/fixtures/tile-grid.json.gz")).unwrap();
    let f: Golden = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let raw = tile_grid::paint(&c.input).unwrap_or_else(|e| panic!("{} paint: {e:#}", c.name));
        assert_eq!([raw.width, raw.height], [c.width, c.height]);
        same(&raw.red, &c.red, c.width, &c.name);
        let seeds = c
            .seeds
            .into_iter()
            .map(|p| p.map(|v| v.unwrap_or(f64::NAN)))
            .collect::<Vec<_>>();
        let finished = tile_grid::prepare(&c.input, &c.edges, &seeds)
            .unwrap_or_else(|e| panic!("{} final: {e:#}", c.name));
        same(finished.cells(), &c.cells, c.width, &c.name);
    }
}
