//! Scalar Source order used as the independent reference for the sample envelope.
use super::{Arc, Car, DriveEdge, on_carriageway};
fn scalar(point: [f64; 2], edges: &[Arc<DriveEdge>]) -> bool {
    for e in edges {
        let raw = e.raw();
        if raw.bridge || raw.tunnel {
            continue;
        }
        let right = raw.kerb.and_then(|v| v[0]).unwrap_or(raw.width / 2.);
        let left = raw.kerb.and_then(|v| v[1]).unwrap_or(raw.width / 2.);
        let reach = right.max(left);
        for pair in raw.pts.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if point[0] < a[0].min(b[0]) - reach
                || point[0] > a[0].max(b[0]) + reach
                || point[1] < a[1].min(b[1]) - reach
                || point[1] > a[1].max(b[1]) + reach
            {
                continue;
            }
            let on_left =
                (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]) > 0.;
            if super::super::offers::segment_distance(point, a, b)
                < (if on_left { left } else { right } - 0.8).max(0.5)
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn every_ujezd_offer_matches_the_sample_first_query() {
    let index = Arc::new(
        crate::MapIndex::decode(include_bytes!(
            "../../../../tests/fixtures/ujezd/parking-index.json"
        ))
        .unwrap(),
    );
    let json = crate::unpack(include_bytes!(
        "../../../../tests/fixtures/ujezd/2_2.parking-source.json.gz"
    ))
    .unwrap();
    let tile = crate::TileMetadata::decode(&json, &index, 2, 2).unwrap();
    let receipt = tile.prepare_parking_inputs(index, &json).unwrap();
    let mut graph = sop_core::network::DriveGraph::default();
    let batch = graph
        .add_batch(crate::navigation::Input::prepare(&tile).unwrap().drive)
        .unwrap();
    let offers =
        super::super::offers::prepare(receipt.inputs(), batch.edges(), 4 * 1024 * 1024).unwrap();
    // The parking_inputs integration test pins the full Source census.
    // Exercise both lot and kerb offers here, even when lane geometry changes.
    assert!(offers.lot_count > 0 && offers.lot_count < offers.slots.len());
    let mut results = [0; 2];
    for slot in &offers.slots {
        for h in [slot.heading, slot.heading + 1.3] {
            let car = Car::new(slot.point[0], slot.point[1], h);
            let hit = on_carriageway(&car, batch.edges());
            assert_eq!(
                hit,
                car.world_samples()
                    .any(|point| scalar(point, batch.edges()))
            );
            results[usize::from(hit)] += 1;
        }
    }
    assert!(results.into_iter().all(|n| n > 0));
}
