//! Actual-map cold worker identity, bounds and cancellation; no scene or GPU.
#[allow(dead_code)]
#[path = "../src/assets.rs"]
mod assets;
#[allow(dead_code)]
#[path = "../src/native_footfall.rs"]
mod native_footfall;
use native_footfall::{WORKER_BYTES, Work};
use sop_core::network::{GraphBudget, GraphLimits, WalkGraph};
use sop_world::MapIndex;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn actual() -> (Arc<MapIndex>, Vec<u8>, Vec<u8>) {
    let p = root().join("public/data/praha_now");
    (
        Arc::new(MapIndex::decode(&std::fs::read(p.join("index.json")).unwrap()).unwrap()),
        std::fs::read(p.join("footfall.json")).unwrap(),
        std::fs::read(p.join("footfall.png")).unwrap(),
    )
}
#[tokio::test]
#[ignore = "requires local genuine Praha map data"]
async fn actual_praha_decode_and_owner_publication_release_the_same_budget() {
    let (index, meta, png) = actual();
    let budget = GraphBudget::new(GraphLimits::default());
    let graph = WalkGraph::with_budget(budget.clone());
    let work = Work::reserve(index.clone(), &graph, 7).unwrap();
    assert_eq!(Arc::strong_count(&index), 1, "worker must not pin city surveys");
    assert_eq!(work.epoch(), 7);
    assert_eq!(budget.usage().bytes, WORKER_BYTES);
    let source =
        assets::Assets::new(root().join("public/data/praha_now").to_str().unwrap()).unwrap();
    let (work, m, p) = work.fetch(&source).await.unwrap();
    assert_eq!(m, meta);
    assert_eq!(p, png);
    let prepared = work.run(m, p).publish(7, &index, &graph).unwrap();
    assert!(prepared.owns(&index, &graph));
    assert_eq!(Arc::strong_count(&index), 1, "published density is independent of survey storage");
    assert_eq!(
        prepared.field(&index, &graph).unwrap().dimensions(),
        [1382, 1048]
    );
    assert_eq!(
        prepared.hashes(),
        (
            sop_world::asset_hash::sha256(&meta),
            sop_world::asset_hash::sha256(&png)
        )
    );
    let value = prepared
        .field(&index, &graph)
        .unwrap()
        .at(-4191.7086831193865, 2248.0276864637276)
        .unwrap();
    assert!(value.is_finite() && (0. ..=1.).contains(&value));
    // The immutable borrow freezes actual graph weights until sampler drop.
    let sampler = prepared.sampler(&index, &graph, graph.edges()).unwrap();
    assert_eq!(sampler.total(), 0.);
    drop(sampler);
    let foreign_index = Arc::new(
        MapIndex::decode(&std::fs::read(root().join("public/data/praha_now/index.json")).unwrap())
            .unwrap(),
    );
    let foreign_graph = WalkGraph::with_budget(budget.clone());
    assert!(prepared.field(&foreign_index, &graph).is_err());
    assert!(prepared.field(&index, &foreign_graph).is_err());
    let retained = budget.usage().bytes;
    assert!(retained >= prepared.retained_bytes());
    println!(
        "actual Praha Footfall sample={value:.17}, retained={retained}, value_receipt={}",
        prepared.retained_bytes()
    );
    drop(prepared);
    assert_eq!(budget.usage().bytes, 0);
    for (epoch, foreign) in [(8, false), (7, true)] {
        let done = Work::reserve(index.clone(), &graph, 7)
            .unwrap()
            .run(meta.clone(), png.clone());
        assert!(
            done.publish(epoch, if foreign { &foreign_index } else { &index }, &graph)
                .is_err()
        );
        assert_eq!(budget.usage().bytes, 0);
    }
    let work = Work::reserve(index.clone(), &graph, 7).unwrap();
    work.cancel_flag().store(true, Ordering::Release);
    assert!(work.run(meta, png).publish(7, &index, &graph).is_err());
    assert_eq!(budget.usage().bytes, 0);
    let full = budget.reserve_memory(budget.limits().bytes).unwrap();
    assert!(Work::reserve(index, &graph, 7).is_err());
    drop(full);
    assert_eq!(budget.usage().bytes, 0);
}
#[test]
fn corrupt_or_oversized_input_and_cancel_never_publish() {
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"footfall","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
    let budget = GraphBudget::new(GraphLimits::default());
    let graph = WalkGraph::with_budget(budget.clone());
    for (meta, png) in [
        (b"{}".to_vec(), vec![]),
        (vec![0; native_footfall::META_LIMIT + 1], vec![]),
        (
            br#"{"size":[4294967295,4294967295],"box":[0,0,1,1],"cell":1}"#.to_vec(),
            vec![],
        ),
    ] {
        assert!(
            Work::reserve(index.clone(), &graph, 1)
                .unwrap()
                .run(meta, png)
                .publish(1, &index, &graph)
                .is_err()
        );
        assert_eq!(budget.usage().bytes, 0);
    }
}
