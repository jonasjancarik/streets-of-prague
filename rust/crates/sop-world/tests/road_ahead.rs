use sop_core::network::{DriveGraph, RawStreetEdge};
use sop_world::{
    MapIndex,
    streaming::{Budget, Cache, Coverage, Demand, RoadAhead, TileId},
};

fn edge(u: &str, v: &str, a: [i32; 2], b: [i32; 2]) -> RawStreetEdge {
    serde_json::from_value(serde_json::json!({"u":u,"v":v,"id":format!("{u}-{v}"),"pts":[a,b],"hw":"residential","width":6,"oneway":true})).unwrap()
}

fn predict(v: f64, level: i32, stale: bool) -> RoadAhead {
    let index=MapIndex::decode(br#"{"format":2,"area":"ujezd","built":"test","size":[120,80],"origin":[0,0],"tile":40,"cols":3,"rows":2,"tiles":[[0,0,0],[1,0,0],[2,0,0],[1,1,0]],"terrain":{"n":3,"step":20}}"#).unwrap();
    let mut graph = DriveGraph::default();
    let batch = graph
        .add_batch(vec![
            edge("a", "b", [1, 20], [60, 20]),
            edge("b", "c", [60, 20], [119, 20]),
            edge("b", "d", [60, 20], [60, 79]),
            edge("b", "a", [60, 20], [1, 20]),
        ])
        .unwrap();
    let local = batch.edges().to_vec();
    if stale {
        assert!(graph.release(batch).is_ok())
    }
    RoadAhead::predict(
        &Coverage::new(&index),
        &graph,
        &local,
        [55., 20.],
        [v, 0.],
        Some(level),
    )
}

#[test]
fn branches_reversal_and_fallback() {
    let forward = predict(12., 0, false);
    assert!(forward.rank(TileId(2, 0)) < forward.rank(TileId(1, 1)));
    assert!(forward.rank(TileId(1, 1)) < u16::MAX);
    assert_eq!(forward.rank(TileId(0, 0)), u16::MAX);
    let reverse = predict(-12., 0, false);
    assert!(reverse.rank(TileId(0, 0)) < u16::MAX);
    for r in [
        reverse,
        predict(4., 0, false),
        predict(12., 1, false),
        predict(12., 0, true),
    ] {
        assert_eq!(r.rank(TileId(2, 0)), u16::MAX);
    }
}

#[test]
fn preserves_required_work_admission_and_budget() {
    let road = predict(12., 0, false);
    let dispatch = |road: Option<&RoadAhead>, reject: bool| {
        let mut cache = Cache::<()>::new(Budget {
            jobs: 5,
            ..Budget::default()
        })
        .unwrap();
        cache
            .reconcile(
                [
                    (5, 7, true, false),
                    (4, 7, false, true),
                    (3, 0, false, false),
                    (0, 1, false, false),
                    (2, 1, false, false),
                ]
                .map(|(i, priority, required, cpu_required)| Demand {
                    tile: TileId(i, 0),
                    priority,
                    required,
                    cpu_required,
                    gpu_requested: true,
                }),
            )
            .unwrap();
        cache
            .requests_along_road(1, road, |_, t| !reject || t.tile.0 != 2)
            .iter()
            .map(|t| t.tile.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(dispatch(None, false), [4, 5, 3, 0]);
    assert_eq!(dispatch(Some(&road), false), [4, 5, 3, 2]);
    assert_eq!(dispatch(Some(&road), true), [4, 5, 3, 0]);
}

#[test]
#[ignore = "requires local Prague survey"]
fn survey_boundary() {
    use sop_world::navigation::Input;
    let root = std::path::PathBuf::from(std::env::var_os("SOP_SURVEY_DATA").unwrap());
    let index = MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
    let coverage = Coverage::new(&index);
    let mut total = 0;
    let mut hits = 0;
    for i in 68..=70 {
        for j in 51..=53 {
            let bytes = std::fs::read(root.join(format!("tiles/{i}_{j}.json"))).unwrap();
            let input = Input::prepare_metadata(&index, TileId(i, j), &bytes, &|| false).unwrap();
            let mut graph = DriveGraph::default();
            let batch = graph.add_batch(input.drive).unwrap();
            for e in batch.edges() {
                let path = e.path();
                let p = path.at(0.);
                if coverage.at([p.x, p.y]) != Some(TileId(i, j)) {
                    continue;
                }
                let end = path.at(path.length().min(90.));
                let Some(next) = coverage.at([end.x, end.y]) else {
                    continue;
                };
                if next == TileId(i, j) {
                    continue;
                }
                total += 1;
                let r = RoadAhead::predict(
                    &coverage,
                    &graph,
                    batch.edges(),
                    [p.x, p.y],
                    [15. * p.ang.cos(), 15. * p.ang.sin()],
                    None,
                );
                hits += usize::from(r.rank(next) < u16::MAX);
            }
        }
    }
    println!("same-edge crossings predicted {hits}/{total}");
    assert!(hits > 0);
}
