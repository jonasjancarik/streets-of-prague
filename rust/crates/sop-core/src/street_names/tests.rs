use super::*;
use crate::network::GraphLimits;
use serde_json::Value;
fn edge(name: &str) -> RawStreetEdge {
    serde_json::from_value(serde_json::json!({"id":"same","u":"a","v":"b","hw":"residential","width":2.,"name":name,"pts":[[0.,0.],[40.,0.]]})).unwrap()
}
#[test]
fn actual_source_cells_order_rank_strict_radius_and_real_ujezd_queries() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/street-names.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let edges: Vec<RawStreetEdge> = serde_json::from_value(case["edges"].clone()).unwrap();
        let order: Vec<usize> = serde_json::from_value(case["order"].clone()).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let index =
            StreetNames::prepare(&budget, order.iter().map(|&i| &edges[i]), Limits::default())
                .unwrap();
        let stats = index.stats();
        assert_eq!(
            stats.unique_edges,
            case["unique_edges"].as_u64().unwrap() as usize,
            "{}",
            case["name"]
        );
        assert_eq!(stats.segments, case["segments"].as_u64().unwrap() as usize);
        assert_eq!(
            stats.cell_entries,
            case["cell_entries"].as_u64().unwrap() as usize
        );
        assert_eq!(stats.input_edges, order.len());
        assert_eq!(budget.usage().bytes, index.retained_bytes());
        for q in case["queries"].as_array().unwrap() {
            let actual = index
                .at(
                    q["x"].as_f64().unwrap(),
                    q["y"].as_f64().unwrap(),
                    q["max_d"].as_f64().unwrap(),
                )
                .unwrap();
            assert_eq!(actual, q["expected"].as_str(), "{} {q}", case["name"]);
            let mut query = StreetQuery::new(
                [q["x"].as_f64().unwrap(), q["y"].as_f64().unwrap()],
                q["max_d"].as_f64().unwrap(),
            )
            .unwrap();
            // The streaming owner visits batches in tile order, not graph order.
            for (serial, &i) in order.iter().enumerate().rev() {
                query.visit(&edges[i], false, serial as u64).unwrap();
            }
            assert_eq!(query.name(), actual, "{} {q}", case["name"]);
            if let Some(name) = actual {
                assert!(
                    edges
                        .iter()
                        .any(|e| e.name.as_deref().is_some_and(|s| std::ptr::eq(s, name))),
                    "returned name must borrow actual source storage"
                );
            }
        }
        drop(index);
        assert_eq!(budget.usage().bytes, 0);
    }
}
#[test]
fn streaming_drive_precedes_walk_and_a_work_refusal_is_not_an_empty_street() {
    let walk = edge("walk");
    let drive = edge("drive");
    let mut query = StreetQuery::new([2., 0.], 14.).unwrap();
    query.visit(&walk, true, 1).unwrap();
    query.visit(&drive, false, 99).unwrap();
    assert_eq!(query.name(), Some("drive"));
    let mut query = StreetQuery::new([2., 14.], 14.).unwrap();
    query.visit(&drive, false, 1).unwrap();
    assert_eq!(query.name(), None);
    let mut query = StreetQuery::new([2., 0.], 14.).unwrap();
    query.work = Work::new(1);
    assert!(query.visit(&drive, false, 1).is_err());
}

#[test]
fn complete_refusals_return_all_budget_and_query_limits_are_not_false_none() {
    let e = edge("borrowed");
    let budget = GraphBudget::new(GraphLimits::default());
    for limits in [
        Limits {
            edges: 1,
            ..Default::default()
        },
        Limits {
            segments: 1,
            cell_entries: 1,
            ..Default::default()
        },
        Limits {
            build_work: 1,
            ..Default::default()
        },
        Limits {
            bytes: 1,
            ..Default::default()
        },
    ] {
        assert!(StreetNames::prepare(&budget, [&e, &e], limits).is_err());
        assert_eq!(budget.usage().bytes, 0);
    }
    let tiny = GraphBudget::new(GraphLimits {
        bytes: 1,
        ..Default::default()
    });
    assert!(StreetNames::prepare(&tiny, [&e], Limits::default()).is_err());
    assert_eq!(tiny.usage().bytes, 0);
    let index = StreetNames::prepare(
        &budget,
        [&e],
        Limits {
            query_work: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(matches!(index.at(0., 0., 35.), Err(NetworkError::Limit(_))));
    assert!(index.at(f64::NAN, 0., 35.).is_err());
    assert!(index.at(0., 0., f64::INFINITY).is_err());
    assert!(index.at(0., 0., -1.).is_err());
    drop(index);
    assert_eq!(budget.usage().bytes, 0);
    let mut invalid = edge("invalid");
    invalid.pts[0][0] = f64::INFINITY;
    assert!(StreetNames::prepare(&budget, [&invalid], Limits::default()).is_err());
    assert_eq!(budget.usage().bytes, 0);
}
