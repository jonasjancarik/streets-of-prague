//! Genuine Praha Metro network/owner and watched timeline. No scene/GPU proof.
#[allow(dead_code)]
#[path = "../src/assets.rs"]
mod assets;
#[allow(dead_code)]
#[path = "../src/native_footfall.rs"]
mod native_footfall;
#[allow(dead_code)]
#[path = "../src/native_metro_network.rs"]
mod native_metro_network;
use sop_core::{
    clock::Clock,
    metro_trip::{Phase, Trip},
    network::{GraphBudget, GraphLimits, WalkGraph},
};
use sop_world::{MapIndex, metro_markers::Catalogue, streaming::Coverage};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn raw() -> (Arc<MapIndex>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let p = root().join("public/data/praha_now");
    (
        Arc::new(MapIndex::decode(&std::fs::read(p.join("index.json")).unwrap()).unwrap()),
        std::fs::read(p.join("metro.json")).unwrap(),
        std::fs::read(p.join("footfall.json")).unwrap(),
        std::fs::read(p.join("footfall.png")).unwrap(),
    )
}
#[tokio::test]
#[ignore = "requires actual local Praha map"]
async fn actual_praha_paid_track_plan_and_clock_keep_real_map_graph_ownership() {
    let (index, raw, _, _) = raw();
    let catalogue = Arc::new(Catalogue::decode(index.clone(), &raw).unwrap());
    let budget = GraphBudget::new(GraphLimits {
        bytes: 128 * 1024 * 1024,
        ..Default::default()
    });
    let graph = WalkGraph::with_budget(budget.clone());
    let work = native_metro_network::Work::reserve(catalogue.clone(), &graph, 11).unwrap();
    assert_eq!(work.epoch(), 11);
    let source =
        assets::Assets::new(root().join("public/data/praha_now").to_str().unwrap()).unwrap();
    let (work, m, p, r) = work.fetch(&source).await.unwrap();
    let done = tokio::task::spawn_blocking(move || work.run(m, p, r))
        .await
        .unwrap();
    let prepared = done.publish(11, &index, &graph, &catalogue).unwrap();
    assert!(prepared.owns(&index, &graph, &catalogue));
    assert!(Arc::ptr_eq(prepared.geometry.network(), &prepared.network));
    assert_eq!(prepared.geometry.lines().len(), 19);
    assert_eq!(prepared.geometry.earth().len(), 216);
    for (line, mesh) in prepared
        .network
        .lines()
        .iter()
        .zip(prepared.geometry.lines())
    {
        if let Some(rail) = &line.rail {
            assert_eq!(mesh.train.len(), sop_world::models::metro_ride::RAIL_VERTICES);
            assert_eq!(mesh.tunnels.is_empty(), rail.tunnels.is_empty());
        } else {
            assert_eq!(mesh.train.len(), 144);
            assert!(mesh.tunnels.len() > line.track.points().len() * 12 * 6);
        }
        assert_eq!(mesh.tunnels.len() % 3, 0);
    }
    assert_eq!(
        prepared
            .network
            .lines()
            .iter()
            .map(|l| l.stops.len())
            .collect::<Vec<_>>(),
        [16, 24, 20, 3, 2, 2, 2, 2, 2, 3, 2, 4, 3, 3, 4, 3, 2, 2, 4]
    );
    let from = prepared
        .network
        .stations()
        .iter()
        .position(|s| s.name == "Malostranská")
        .unwrap();
    let to = prepared
        .network
        .stations()
        .iter()
        .position(|s| s.name == "Staroměstská")
        .unwrap();
    let plan = prepared.network.plan(from, to).unwrap().unwrap();
    let legs: Vec<_> = plan.legs().collect();
    assert_eq!(legs.len(), 1);
    assert_eq!((legs[0].line, legs[0].from, legs[0].to), (0, 9, 8));
    let mut clock = Clock {
        t: 43_200.,
        linked_time: false,
    };
    let mut draws = 0;
    let mut trip = Trip::begin(prepared.network.clone(), from, to, &clock, &mut || {
        draws += 1;
        0.5
    })
    .unwrap()
    .unwrap();
    assert_eq!(draws, 1);
    assert_eq!(trip.steps().len(), 2);
    assert_eq!(trip.steps()[0].to, 150.);
    assert_eq!(trip.steps()[1].to - trip.steps()[1].from, 85.);
    assert!((trip.steps()[1].real - (770.2 / 70. + 0.8)).abs() < 1e-10);
    assert_eq!(trip.total(), 235.);
    let coverage = Coverage::new(&index);
    assert!(
        trip.loaded_ahead(&mut |p| coverage.at(p).is_some())
            .unwrap()
    ); // real data coverage, NOT ready terrain.
    let first = trip.picture().unwrap();
    assert_eq!(first.direction, -1.);
    assert!(first.train.is_none());
    assert_eq!(first.view_height(), 172.);
    for _ in 0..200 {
        trip.tick(&mut clock, 1. / 60., &mut |_| true).unwrap();
    } // logical timeline fixture, no terrain-readiness claim.
    assert!(trip.picture().unwrap().train.is_some());
    assert!(trip.skip(&mut clock).arrived);
    assert_eq!(trip.phase(), Phase::Arriving);
    assert!((clock.t - 43_435.).abs() < 1e-7); // Source f64 clock accumulates every watched frame.
    for i in 0..5 {
        let p = trip
            .picture()
            .unwrap()
            .car(&prepared.network.lines()[0].track, i)
            .unwrap();
        assert!(p.x.is_finite() && p.y.is_finite());
    }
    println!(
        "Praha Metro actual A9→8: track770.2m/game85s/watch{}s, receipt{}B/shared{}B",
        3. + trip.steps()[1].real,
        prepared.retained_bytes(),
        budget.usage().bytes
    );
    drop(trip);
    drop(prepared);
    assert_eq!(budget.usage().bytes, 0);
}
#[test]
#[ignore = "requires actual local Praha map"]
fn actual_network_foreign_stale_cancel_and_changed_source_refuse_without_leaks() {
    let (index, raw, meta, png) = raw();
    let catalogue = Arc::new(Catalogue::decode(index.clone(), &raw).unwrap());
    let foreign = Arc::new(Catalogue::decode(index.clone(), &raw).unwrap());
    let budget = GraphBudget::new(GraphLimits::default());
    let graph = WalkGraph::with_budget(budget.clone());
    for (epoch, other, cancel, change) in [
        (12, false, false, false),
        (11, true, false, false),
        (11, false, true, false),
        (11, false, false, true),
    ] {
        let work = native_metro_network::Work::reserve(catalogue.clone(), &graph, 11).unwrap();
        if cancel {
            work.cancel_flag().store(true, Ordering::Release);
        }
        let mut r = raw.clone();
        if change {
            r.push(b' ');
        }
        assert!(
            work.run(meta.clone(), png.clone(), r)
                .publish(
                    epoch,
                    &index,
                    &graph,
                    if other { &foreign } else { &catalogue }
                )
                .is_err()
        );
        assert_eq!(budget.usage().bytes, 0);
    }
}
