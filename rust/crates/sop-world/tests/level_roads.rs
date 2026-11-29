use serde::Deserialize;
use sop_world::{
    TileMetadata,
    levels::{Grid, Level, Mask, Ramps},
};
#[derive(Deserialize)]
struct Line {
    source: usize,
    level: usize,
    pts: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    tile: TileMetadata,
    cells: Vec<Vec<u8>>,
    expected: Vec<Line>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[test]
fn source_named_and_mostly_sampled_level_selection() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/level-roads.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    for c in g.cases {
        let b = c.tile.r#box;
        let levels = c
            .cells
            .into_iter()
            .map(|cells| Level {
                grid: Grid {
                    heights: vec![0.; 4],
                    n: 2,
                    step: 1.,
                    corner: [b[0], b[1]],
                },
                ramps: Ramps::new(&[]).unwrap(),
                mask: Mask {
                    cells,
                    bounds: b,
                    width: ((b[2] - b[0]) * 2.).ceil() as usize,
                    height: ((b[3] - b[1]) * 2.).ceil() as usize,
                },
            })
            .collect::<Vec<_>>();
        let mut got = sop_world::roads::level_lines(&c.tile, &levels).unwrap();
        let mut expected = c.expected;
        got.sort_by_key(|l| (l.source, l.level));
        expected.sort_by_key(|l| (l.source, l.level));
        assert_eq!(got.len(), expected.len(), "{} spans", c.name);
        for (a, b) in got.iter().zip(expected) {
            assert_eq!(
                (a.source, a.level),
                (b.source, b.level),
                "{} selection",
                c.name
            );
            assert_eq!(a.pts.len(), b.pts.len(), "{} points", c.name);
            for (p, q) in a.pts.iter().zip(b.pts) {
                assert!(
                    (p[0] - q[0]).abs() < 1e-8 && (p[1] - q[1]).abs() < 1e-8,
                    "{} clipped point {p:?} != {q:?}",
                    c.name
                );
            }
        }
    }
}
