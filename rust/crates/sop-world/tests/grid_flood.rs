use serde::Deserialize;
use sop_world::{raster::Geo, steps::Edge, tile_grid};
#[derive(Deserialize)]
struct GeoInput {
    size: [f64; 2],
    origin: [f64; 2],
}
#[derive(Deserialize)]
struct Query {
    x: f64,
    y: f64,
    index: i64,
    cell: u8,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    geo: GeoInput,
    width: usize,
    height: usize,
    red: Vec<u8>,
    seeds: Vec<[Option<f64>; 2]>,
    edges: Vec<Edge>,
    cells: Vec<u8>,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[test]
fn actual_source_threshold_step_stamps_reachability_and_grid_queries() {
    let f: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/grid-flood.json.gz")).unwrap(),
    )
    .unwrap();
    for c in f.cases {
        let geo = Geo {
            size: c.geo.size,
            origin: c.geo.origin,
        };
        let seeds = c
            .seeds
            .iter()
            .map(|p| p.map(|v| v.unwrap_or(f64::NAN)))
            .collect::<Vec<_>>();
        let grid = tile_grid::finish(geo, c.red, &c.edges, &seeds).unwrap();
        assert_eq!(grid.dimensions(), [c.width, c.height]);
        assert_eq!(grid.cells(), c.cells, "{}", c.name);
        for q in c.queries {
            assert_eq!(
                grid.index_at(q.x, q.y).map_or(-1, |i| i as i64),
                q.index,
                "{}",
                c.name
            );
            assert_eq!(grid.at(q.x, q.y), q.cell, "{}", c.name);
        }
        assert!(grid.retained_bytes() >= grid.cells().len());
        assert_eq!(grid.into_cells(), c.cells);
    }
}
#[test]
fn unpublished_grid_rejects_invalid_input_and_resource_work_before_publication() {
    let geo = Geo {
        size: [8., 8.],
        origin: [4., 4.],
    };
    assert!(tile_grid::finish(geo, vec![0; 255], &[], &[]).is_err());
    assert!(
        tile_grid::finish(
            Geo {
                size: [f64::NAN, 8.],
                ..geo
            },
            vec![0; 256],
            &[],
            &[]
        )
        .is_err()
    );
    let e = Edge {
        a: [0., 0.],
        b: [100000., 0.],
        nx: 1.,
        ny: 0.,
        ha: 0.,
        hb: 0.,
        drop: 0.,
        wet: false,
        parapet: false,
        railing: false,
        first: true,
        last: true,
    };
    assert!(tile_grid::finish(geo, vec![0; 256], &vec![e; 100], &[]).is_err());
    let all_enclosed = tile_grid::finish(geo, vec![0; 256], &[], &[]).unwrap();
    assert!(all_enclosed.cells().iter().all(|v| *v == 254));
    let open = tile_grid::finish(geo, vec![0; 256], &[], &[[0., 0.]]).unwrap();
    assert!(open.cells().iter().all(|v| *v == 0));
}
