//! Actual-map ticket lifetime, independent of geometry/GPU qualification.
#[path = "../src/native_crowd_support.rs"]
mod support;

#[test]
fn accepted_constructor_support_survives_candidate_until_fixed_handoff() {
    use sop_core::network::{GraphBudget, GraphLimits};
    use sop_world::{
        MapIndex,
        streaming::{Budget, Cache, Coverage, Demand, TileId},
    };
    use std::{path::PathBuf, sync::Arc};
    let data = std::env::var_os("SOP_TEST_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
        });
    let raw = std::fs::read(data.join("index.json")).unwrap();
    let map = Arc::new(MapIndex::decode(&raw).unwrap());
    let coverage = Coverage::new(&map);
    let budget = GraphBudget::new(GraphLimits {
        bytes: 128 * 1024 * 1024,
        ..Default::default()
    });
    let baseline = budget.usage().bytes;
    let mut pins = support::SupportPins::new(2, &map, &budget).unwrap();
    assert!(budget.usage().bytes > baseline);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 1024,
        gpu_bytes: 1024,
    })
    .unwrap();
    let home = TileId(52, 61);
    cache
        .reconcile([Demand {
            tile: home,
            required: true,
            priority: 0,
        }])
        .unwrap();
    let first = cache.requests()[0];
    assert!(cache.finish(first, Ok((1_u8, 1))));
    assert!(cache.coarse_ready(first, 1));
    pins.add(first).unwrap();
    // Two actual consecutive support tiles from the failed cold IO trace.
    // The old one-rectangle policy repeatedly retired/rebuilt these Worlds.
    let regions = [
        [[-4201.13, 2083.32], [-4163.89, 2223.63]],
        [[-4340., 2240.], [-4330., 2250.]],
    ];
    for region in regions {
        let lo = coverage.at(region[0]).unwrap();
        let hi = coverage.at(region[1]).unwrap();
        let mut demand: Vec<_> = pins
            .tickets()
            .iter()
            .map(|t| Demand {
                tile: t.tile,
                required: true,
                priority: 0,
            })
            .collect();
        for i in lo.0..=hi.0 {
            for j in lo.1..=hi.1 {
                demand.push(Demand {
                    tile: TileId(i, j),
                    required: true,
                    priority: 0,
                });
            }
        }
        assert!(cache.reconcile(demand).unwrap().is_empty());
        for t in cache.requests() {
            assert!(cache.finish(t, Ok((1, 1))));
            assert!(cache.coarse_ready(t, 1));
        }
        pins.capture(&cache, &coverage, Some(region)).unwrap();
    }
    assert_eq!(pins.tickets().len(), 3);
    let accepted = pins.tickets().to_vec();
    assert!(!pins.completed(2));
    // Constructor completion -> candidate initial scatter keeps the same bank.
    pins.capture(&cache, &coverage, Some(regions[0])).unwrap();
    assert_eq!(pins.tickets(), accepted);
    assert!(cache.requests().is_empty());
    assert!(!pins.matches(1, &map));
    assert!(!pins.matches(2, &Arc::new(MapIndex::decode(&raw).unwrap())));
    pins.publish(2).unwrap();
    assert!(pins.published());
    assert!(pins.publish(2).is_err());
    pins.capture(&cache, &coverage, None).unwrap();
    assert!(pins.completed(2));
    assert!(!pins.completed(3));
    for t in &accepted {
        assert!(cache.playable(t.tile));
        assert_eq!(cache.resident(t.tile).unwrap().ticket, *t);
    }
    // The live host releases only after its complete positive fixed credit.
    println!(
        "support_owner={} charge={} tickets={:?}",
        std::mem::size_of::<support::SupportPins>(),
        budget.usage().bytes - baseline,
        accepted
    );
    drop(pins);
    assert_eq!(budget.usage().bytes, baseline);
}
