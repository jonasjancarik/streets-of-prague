use serde::Deserialize;
use sop_world::{
    bounded::Structure,
    levels::{self, Grades, Mask, Ramps},
    unpack,
};
type Sample = (f64, f64, Option<u8>, Option<f64>);
#[derive(Deserialize)]
struct Case {
    name: String,
    r#box: [f64; 4],
    n: usize,
    step: f64,
    r#ref: f64,
    structures: Vec<Structure>,
    words: Vec<u16>,
    grades: Vec<levels::Grade>,
    samples: Vec<Vec<Sample>>,
    decoded: Vec<Vec<Option<f64>>>,
    masks: Vec<Vec<u8>>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
fn close(actual: f64, expected: Option<f64>, context: &str) {
    match expected {
        None => assert!(actual.is_nan(), "{context}: expected NaN, got {actual}"),
        Some(v) => assert!((actual - v).abs() < 1e-8, "{context}: {actual} != {v}"),
    }
}
#[test]
fn source_level_lattices_stairs_grades_and_canvas_masks() {
    check_source();
}
#[test]
fn exact_canvas_mask_parity_gate() {
    let fixture: serde_json::Value = serde_json::from_slice(
        &unpack(include_bytes!(
            "../../../tests/fixtures/canvas-masks.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 598);
    for c in cases {
        let bounds: [f64; 4] = serde_json::from_value(c["box"].clone()).unwrap();
        let polys: Vec<sop_world::bounded::Polygon> =
            serde_json::from_value(c["polys"].clone()).unwrap();
        let mask = Mask::new(bounds, &polys).unwrap_or_else(|e| panic!("{}: {e}", c["name"]));
        assert_eq!(mask.width, c["width"].as_u64().unwrap() as usize);
        assert_eq!(mask.height, c["height"].as_u64().unwrap() as usize);
        let expected: Vec<u8> = serde_json::from_value(c["cells"].clone()).unwrap();
        assert_eq!(mask.cells, expected, "{}", c["name"]);
    }
}
fn check_source() {
    let golden: Golden = serde_json::from_slice(
        &unpack(include_bytes!("../../../tests/fixtures/levels.json.gz")).unwrap(),
    )
    .unwrap();
    for c in golden.cases {
        let meta = sop_world::TerrainMetadata {
            n: c.n,
            step: c.step,
            unit: 0.1,
            bare: None, structures: None,
        };
        let bytes = c
            .words
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let grids = levels::decode(
            &bytes,
            &meta,
            c.structures.len(),
            c.r#ref,
            [c.r#box[0], c.r#box[1]],
        )
        .unwrap();
        let grades = Grades::new(&c.grades).unwrap();
        for (i, (g, s)) in grids.iter().zip(&c.structures).enumerate() {
            for (&h, &want) in g.heights.iter().zip(&c.decoded[i]) {
                close(h, want, &c.name);
            }
            let ramps = Ramps::new(&s.ramps).unwrap();
            for &(x, y, side, want) in &c.samples[i] {
                let h = grades.sample(
                    &c.grades,
                    || ramps.sample(&s.ramps, || g.sample(x, y), x, y, c.r#ref),
                    [x, y],
                    s.level,
                    side,
                    c.r#ref,
                );
                close(
                    h,
                    want,
                    &format!("{} {x},{y} level {} side {side:?}", c.name, s.level),
                );
            }
            let mask = Mask::new(c.r#box, &s.polys).unwrap();
            assert_eq!(mask.cells, c.masks[i], "{} level {}", c.name, s.level);
        }
    }
}
#[test]
fn malformed_level_bytes_do_not_become_silent_terrain_fallback() {
    let meta = sop_world::TerrainMetadata {
        n: 3,
        step: 4.,
        unit: 0.1,
        bare: None, structures: None,
    };
    for bytes in [vec![], vec![0; 17], vec![0; 19], vec![0; 36]] {
        assert!(levels::decode(&bytes, &meta, 1, 180., [0., 0.]).is_err());
    }
    assert!(levels::decode(&[0; 18], &meta, 257, 180., [0., 0.]).is_err());
    assert!(Mask::new([0., 0., 1_000_000., 1_000_000.], &[]).is_err());
}
#[test]
fn streamed_world_keeps_water_below_deck_and_ground_below_flyover() {
    use sop_core::{
        play::Ground,
        support::{Hint, Kind, Support, guess},
    };
    use sop_world::{
        HeightGrid, MapIndex, Mesh, TileMetadata,
        bounded::{Tile, TileSurfaces, World},
    };
    let index=std::sync::Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[40,20],"origin":[20,10],"tile":40,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":5,"step":10}}"#).unwrap());
    let m=TileMetadata::decode(br#"{"i":0,"j":0,"box":[-20,-10,20,10],"areas":{"water":[[[[-8,-3],[8,-3],[8,3],[-8,3]]]]},"structures":[{"level":1,"kind":"bridge","polys":[[[[-10,-4],[10,-4],[10,4],[-10,4]]]]}]}"#,&index,0,0).unwrap();
    let s = &m.structures[0];
    let l = levels::Level::new(
        levels::Grid {
            heights: vec![8.; 25],
            n: 5,
            step: 10.,
            corner: [-20., -10.],
        },
        s,
        m.r#box,
    )
    .unwrap();
    let world = World::streamed_tile_with_surfaces(
        index,
        Tile {
            metadata: m,
            grid: HeightGrid {
                heights: vec![0.; 25],
                n: 5,
                step: 10.,
                labels: None,
            },
        },
        Mesh::default(),
        0,
        0,
        TileSurfaces {
            pavement_budget:None,
            tin: None,
            levels: vec![l],
            roofs: None,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(world.blocked(0., 0.));
    assert_eq!(world.cell_at(0., 0., 0, 0.), 255);
    assert_eq!(world.cell_at(0., 0., 1, 8.), 0);
    assert_eq!(world.cell_at(9., 0., 0, 0.), 0);
    assert_eq!(guess(&world, 9., 0.), (0, 0.));
    assert_eq!(guess(&world, 0., 0.), (1, 8.));
    let mut actor = Support::default();
    actor.hint = Some(Hint::Kind(Kind::Ground));
    actor.track(&world, 9., 0.);
    assert_eq!(actor.view(&world).height(9., 0.), 0.);
    actor.hint = Some(Hint::Number(1));
    actor.track(&world, 9., 0.);
    assert_eq!(actor.view(&world).height(9., 0.), 8.);
    assert!(!actor.view(&world).solid(9., 0.));
    actor.hint = Some(Hint::Number(999));
    actor.track(&world, 9., 0.);
    assert_eq!(actor.level, Some(0));
}
