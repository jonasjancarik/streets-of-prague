use sop_core::{city_identity::CityIds, network::DriveGraph, traffic::*};

#[test]
fn a_busway_does_not_spawn_ordinary_cars_beside_the_tram() {
    let mut graph = DriveGraph::default();
    let _roads = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"a","u":"p","v":"q","pts":[[0,0],[200,0]],"hw":"busway","oneway":true,"width":6},
        {"id":"b","u":"r","v":"s","pts":[[0,8],[200,8]],"hw":"primary","oneway":true,"width":6}
    ])).unwrap()).unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let traffic = Traffic::new(&graph, ids, TrafficLimits::default()).unwrap();
    let can_spawn = |edge: usize, kind| {
        let sampler = SpawnSampler::new(&graph, vec![graph.edges()[edge].clone()], kind).unwrap();
        traffic
            .prepare_candidate(&graph, &sampler, &mut || 0.1, &mut |_, _, _| true)
            .unwrap()
            .is_some()
    };
    assert!(!can_spawn(0, SpawnKind::Ordinary));
    assert!(can_spawn(1, SpawnKind::Ordinary));
    assert!(can_spawn(0, SpawnKind::Explicit("bus".into())));
    assert!(!can_spawn(0, SpawnKind::Explicit("garbage".into())));
}

#[test]
fn rosickych_narrow_exclusion_and_bike_birth_on_an_admitted_junction_curve() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/data/praha_now/tiles/51_61.json");
    let tile: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(tile["drive"].clone()).unwrap())
        .unwrap();
    let edge = graph
        .edges()
        .iter()
        .find(|e| e.raw().id == "300107262>300107263>0")
        .unwrap()
        .clone();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    // Invert the Source station draw at the actual R301 slot 12 lane point.
    let start = edge.path().at(0.);
    let station = (-4430.661516281684 - start.x).hypot(2246.2870586819554 - start.y);
    let sample = (station - 4.) / (edge.path().length() - 8.);
    assert!((0. ..1.).contains(&sample));
    let sampler =
        SpawnSampler::new(&graph, vec![edge], SpawnKind::Explicit("bike".into())).unwrap();
    // ce295e034 narrowAt rejects this historic R301 birth (3.75 m two-way).
    assert!(traffic
        .prepare_candidate(&graph, &sampler, &mut || sample, &mut |_, _, _| true)
        .unwrap()
        .is_none());

    // Same tile, real Traffic.spawn(null, [edge], 'bike') and update(1/60)
    // with constant 0.99999 draws on a lane that still admits the birth.
    let edge = graph.edges().iter().find(|e| e.raw().id == "172514>12439698422>0").unwrap();
    let sampler = SpawnSampler::new(&graph, vec![edge.clone()], SpawnKind::Explicit("bike".into())).unwrap();
    let sample = 0.99999;
    let candidate = traffic
        .prepare_candidate(&graph, &sampler, &mut || sample, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    assert!(matches!(
        traffic
            .admit_vehicle(
                &graph,
                candidate,
                &mut |_| true,
                &mut || sample,
                Default::default()
            )
            .unwrap(),
        SpawnOutcome::Spawned(_)
    ));
    let a = &traffic.agents()[0];
    assert!(a.route().station() > a.route().legs()[0].end());
    let p = a.route().lookahead(0.).p;
    let initial = [a.vehicle().car.x, a.vehicle().car.y];
    let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
    let mut input = ControllerInputs {
        near: &mut near,
        parked_cars: None,
        external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    assert!(
        traffic
            .update(&graph, 1. / 60., &mut input, &mut || sample)
            .unwrap()
            .is_empty()
    );
    let c = &traffic.agents()[0].vehicle().car;
    assert!((initial[0] - p.x).hypot(initial[1] - p.y) < 1e-9);
    // Native starts on the connector to avoid a physical jump. Compare after one tick.
    assert!((c.x + 4398.885842749931).hypot(c.y - 2132.6019176551695) < 1e-9);
    assert!((traffic.agents()[0].speed() - 5.39998875).abs() < 1e-9);
    // Velocity follows the chord from Source lookahead(0), excluding its lane-to-curve snap.
    let chord = (4398.885842749931_f64 - 4398.804224290887)
        .hypot(2132.6019176551695 - 2132.639650837784);
    assert!((c.speed() - chord * 60.).abs() < 1e-9);
    assert!(sop_core::play::native_car::readiness_region(c, 0.05).is_ok());
}
