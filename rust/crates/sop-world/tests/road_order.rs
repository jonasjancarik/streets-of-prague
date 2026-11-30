use serde::Deserialize;
use sop_world::road_order::RoadOrder;
use std::collections::BTreeMap;
#[derive(Deserialize)]
struct Case {
    name: String,
    raw: String,
    keys: Vec<String>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[test]
fn actual_source_road_class_enumeration_survives_sorted_geometry_lookup() {
    let bytes =
        sop_world::unpack(include_bytes!("../../../tests/fixtures/road-order.json.gz")).unwrap();
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    for c in f.cases {
        let r = RoadOrder::decode_json(c.raw.as_bytes()).unwrap();
        assert_eq!(r.keys().collect::<Vec<_>>(), c.keys, "{}", c.name);
        let lookup = c
            .keys
            .iter()
            .map(|k| (k.clone(), vec![]))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(
            r.ordered(&lookup)
                .unwrap()
                .map(|(k, _)| k)
                .collect::<Vec<_>>(),
            c.keys
        );
        assert!(r.retained_bytes() < 64 * 1024);
        let mut wrong = lookup;
        wrong.insert("extra changed source class".into(), vec![]);
        assert!(r.ordered(&wrong).is_err());
    }
}
#[test]
fn absent_malformed_and_excessive_source_orders_do_not_become_empty_ready_roads() {
    for raw in [
        "{}",
        "{\"roads\":null}",
        "{\"roads\":[]}",
        "{\"roads\":{}} trailing",
    ] {
        assert!(RoadOrder::decode_json(raw.as_bytes()).is_err());
    }
    let huge = format!(
        "{{\"roads\":{{{}}}}}",
        (0..129)
            .map(|i| format!("\"road{i}\":[]"))
            .collect::<Vec<_>>()
            .join(",")
    );
    assert!(RoadOrder::decode_json(huge.as_bytes()).is_err());
    let huge = format!("{{\"roads\":{{\"{}\":[]}}}}", "a".repeat(129));
    assert!(RoadOrder::decode_json(huge.as_bytes()).is_err());
    let huge = format!("{{\"roads\":{{{}}}}}", vec!["\"same\":[]"; 4097].join(","));
    assert!(RoadOrder::decode_json(huge.as_bytes()).is_err());
}
