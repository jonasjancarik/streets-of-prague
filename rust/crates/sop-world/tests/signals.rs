use serde_json::Value;
use sop_core::network::{GraphBudget, GraphLimits};
use sop_world::{MapIndex, asset_hash::sha256, signals::Source};
use std::{io::Read, sync::Arc};
fn fixture() -> Value {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/signals.json.gz")[..])
        .take(128 * 1024 + 1)
        .read_to_end(&mut raw)
        .unwrap();
    assert!(raw.len() <= 128 * 1024);
    serde_json::from_slice(&raw).unwrap()
}
fn index(f: &Value) -> Arc<MapIndex> {
    Arc::new(MapIndex::decode(&serde_json::to_vec(&f["index"]).unwrap()).unwrap())
}
#[test]
fn actual_source_catalogue_retains_every_pole_crossing_phase_and_map_provenance() {
    let f = fixture();
    let index = index(&f);
    let budget = GraphBudget::new(GraphLimits::default());
    let bytes = f["raw_json"].as_str().unwrap().as_bytes();
    let c = Source::decode(Arc::clone(&index), bytes, &budget).unwrap();
    assert!(c.owns(&index));
    assert!(c.uses_budget(&budget));
    assert!(c.uses_budget(&budget.clone()));
    assert!(!c.uses_budget(&GraphBudget::new(GraphLimits::default())));
    assert!(!c.owns(&Arc::new((*index).clone())));
    assert_eq!(c.source_hash(), sha256(bytes));
    let digest = c
        .source_hash()
        .iter()
        .map(|n| format!("{n:02x}"))
        .collect::<String>();
    assert_eq!(digest, f["data_sha256"]);
    let counts = c.catalogue().counts();
    assert_eq!(
        (
            counts.junctions,
            counts.car_edges,
            counts.walk_edges,
            counts.walk_heads
        ),
        (6, 13, 18, 25)
    );
    let raw: Value = serde_json::from_slice(bytes).unwrap();
    for (id, v) in raw["edges"].as_object().unwrap() {
        let s = c.catalogue().signal(id).unwrap();
        assert_eq!(s.stop, v[0].as_f64().unwrap());
        assert_eq!(s.poles.len(), (v.as_array().unwrap().len() - 3) / 2);
        for (p, q) in s
            .poles
            .iter()
            .zip(v.as_array().unwrap()[3..].as_chunks::<2>().0)
        {
            assert_eq!(*p, [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]);
        }
    }
    for (id, v) in raw["walk"].as_object().unwrap() {
        let s = c.catalogue().walk(id).unwrap();
        for (h, q) in s.heads.iter().zip(v.as_array().unwrap().as_chunks::<5>().0) {
            assert_eq!(h.point, [q[2].as_f64().unwrap(), q[3].as_f64().unwrap()]);
            assert_eq!(
                h.heading,
                q[4].as_f64().unwrap() * std::f64::consts::PI / 180. + std::f64::consts::PI
            );
        }
    }
    assert_eq!(budget.usage().bytes, c.catalogue().retained_bytes());
    assert!(c.preparation_bytes() <= 32 * 1024 * 1024);
    println!(
        "signals ownCPU={} graphCharge={} prepReservation={} counts={counts:?}",
        c.retained_bytes(),
        budget.usage().bytes,
        c.preparation_bytes()
    );
    drop(c);
    assert_eq!(budget.usage().bytes, 0);
    assert_eq!(budget.usage().points, 0);
}
#[test]
fn positive_empty_is_available_but_malformed_duplicate_and_unbounded_data_are_errors() {
    let f = fixture();
    let i = index(&f);
    let budget = GraphBudget::new(GraphLimits::default());
    let empty = Source::decode(Arc::clone(&i), br#"{"junctions":[],"edges":{}}"#, &budget).unwrap();
    assert_eq!(empty.catalogue().counts().car_edges, 0);
    drop(empty);
    for raw in [
        r#"{}"#,
        r#"{"junctions":[[20,20,0]],"edges":{"a":[1,0,2]}}"#,
        r#"{"junctions":[[20,20,0]],"edges":{"a":[1,9,0]}}"#,
        r#"{"junctions":[[20,20,0]],"edges":{"a":[1,0,0,7]}}"#,
        r#"{"junctions":[[20,20,0]],"edges":{},"walk":{"a":[0,0,1,2]}}"#,
        r#"{"junctions":[[20,20,0]],"edges":{"a":[1,0,0],"a":[2,0,0]}}"#,
        r#"{"junctions":[[20,20,0]],"edges":{"a":[1,0,0,1e999,0]}}"#,
    ] {
        assert!(
            Source::decode(Arc::clone(&i), raw.as_bytes(), &budget).is_err(),
            "{raw}"
        );
        assert_eq!(budget.usage().bytes, 0);
    }
    assert!(Source::decode(Arc::clone(&i), &vec![b' '; 4 * 1024 * 1024 + 1], &budget).is_err());
    let deep = format!("{}0{}", "[".repeat(17), "]".repeat(17));
    assert!(Source::decode(i, deep.as_bytes(), &budget).is_err());
}
