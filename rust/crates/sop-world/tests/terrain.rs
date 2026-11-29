use serde::Deserialize;
use sop_world::{
    HeightGrid,
    terrain::{Sampler, StepLine, Terrace},
};
#[derive(Deserialize)]
struct Case {
    name: String,
    n: usize,
    step: f64,
    corner: [f64; 2],
    heights: Vec<f64>,
    labels: Option<Vec<u8>>,
    terraces: Vec<Terrace>,
    lines: Vec<StepLine>,
    unit: f64,
    r#ref: f64,
    samples: Vec<(f64, f64, Option<u8>, Option<f64>)>,
}
#[derive(Deserialize)]
struct Golden {
    tolerance_m: f64,
    cases: Vec<Case>,
}
#[test]
fn matches_reference_label_flat_pad_and_step_line_sampling() {
    let golden: Golden = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/terrain-sampling.json"
    ))
    .unwrap();
    for case in golden.cases {
        let grid = HeightGrid {
            n: case.n,
            step: case.step,
            heights: case.heights,
            labels: case.labels,
        };
        let sampler =
            Sampler::new(&grid, &case.terraces, &case.lines, case.r#ref, case.unit).unwrap();
        for (x, y, side, expected) in case.samples {
            let actual = sampler.sample(&grid, &case.terraces, case.corner, x, y, side);
            if let Some(expected) = expected {
                assert!(
                    (actual - expected).abs() <= golden.tolerance_m,
                    "{} at {x},{y} side {side:?}: {actual} != {expected}",
                    case.name
                );
            } else {
                assert!(actual.is_nan());
            }
        }
    }
}

#[test]
fn streamed_world_uses_flat_pad_and_rejects_unbounded_line_index() {
    use sop_world::{
        MapIndex, Mesh, TileMetadata,
        bounded::{Tile, World},
    };
    use std::sync::Arc;
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
    let metadata=TileMetadata::decode(br#"{"i":0,"j":0,"box":[0,0,20,20],"terraces":[{"label":2,"h":195,"polys":[[[[5,5],[15,5],[15,15],[5,15]]]]}]}"#,&index,0,0).unwrap();
    let grid = HeightGrid {
        n: 3,
        step: 10.,
        heights: vec![0.; 9],
        labels: None,
    };
    let w = World::streamed_tile(index, Tile { metadata, grid }, Mesh::default(), 0, 0).unwrap();
    assert_eq!(w.ground(10., 10.), 15.);
    assert_eq!(w.ground(3., 3.), 0.);
    // The streamed mesh cuts the enclosed pad even where all original lattice
    // corners lie outside it. No terrain triangle ramps between the two sides.
    let ground = &w.mesh.vertices[..w.terrain_triangles * 3];
    assert!(ground.iter().any(|v| v.position[1] == 15.));
    assert!(
        ground
            .as_chunks::<3>()
            .0
            .iter()
            .all(|t| t.iter().all(|v| v.position[1] == t[0].position[1]))
    );
    assert!(w.step_triangles > 0 && !w.mesh.double_sided.is_empty());
    assert!(w.blocked(5.25, 10.));
    assert!(!w.blocked(10., 10.));
    let grid = HeightGrid {
        n: 2,
        step: 4.,
        heights: vec![0.; 4],
        labels: None,
    };
    let line = StepLine {
        l: 0,
        r: 1,
        pts: vec![
            (0., 0., Some(190.), Some(180.)),
            (10_000_000., 10_000_000., Some(190.), Some(180.)),
        ],
    };
    assert!(Sampler::new(&grid, &[], &[line], 180., 0.1).is_err());
    let invalid = HeightGrid {
        n: 0,
        step: 4.,
        heights: vec![],
        labels: None,
    };
    assert!(Sampler::new(&invalid, &[], &[], 180., 0.1).is_err());
}
