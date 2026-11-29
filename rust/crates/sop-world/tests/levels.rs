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
    check_source(false);
}
#[test]
#[ignore = "open parity gate: native coverage differs from Chrome analytic AA at outline pixels"]
fn exact_canvas_mask_parity_gate() {
    check_source(true);
}
fn check_source(exact_masks: bool) {
    let golden: Golden = serde_json::from_slice(
        &unpack(include_bytes!("../../../tests/fixtures/levels.json.gz")).unwrap(),
    )
    .unwrap();
    for c in golden.cases {
        let meta = sop_world::TerrainMetadata {
            n: c.n,
            step: c.step,
            unit: 0.1,
            structures: None,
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
            let errors = mask
                .cells
                .iter()
                .zip(&c.masks[i])
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, (&a, &b))| (i, a, b))
                .collect::<Vec<_>>();
            if exact_masks {
                assert!(
                    errors.is_empty(),
                    "{} level {} Canvas differences {}: {:?}",
                    c.name,
                    s.level,
                    errors.len(),
                    &errors[..errors.len().min(12)]
                );
            } else {
                for &(at, _, _) in &errors {
                    let p = [
                        c.r#box[0] + (at % mask.width) as f64 / 2. + 0.25,
                        c.r#box[3] - (at / mask.width) as f64 / 2. - 0.25,
                    ];
                    let distance = s
                        .polys
                        .iter()
                        .flatten()
                        .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
                        .map(|(a, b)| {
                            let dx = b[0] - a[0];
                            let dy = b[1] - a[1];
                            let d2 = dx * dx + dy * dy;
                            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy)
                                / if d2 == 0. { 1. } else { d2 })
                            .clamp(0., 1.);
                            (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
                        })
                        .fold(f64::INFINITY, f64::min);
                    assert!(
                        distance <= 0.355,
                        "{} mask disagreement away from boundary at {p:?}: {distance}",
                        c.name
                    );
                }
                eprintln!(
                    "{} level {}: {}/{} Canvas boundary cells differ (exact parity gate remains open)",
                    c.name,
                    s.level,
                    errors.len(),
                    mask.cells.len()
                );
            }
        }
    }
}
#[test]
fn malformed_level_bytes_do_not_become_silent_terrain_fallback() {
    let meta = sop_world::TerrainMetadata {
        n: 3,
        step: 4.,
        unit: 0.1,
        structures: None,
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
            tin: None,
            levels: vec![l],
            roofs: None,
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
