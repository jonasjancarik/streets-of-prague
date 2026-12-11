use sop_core::{city_identity::CityIds, network::DriveGraph, traffic::*};

#[test]
fn rosickych_bike_starts_on_its_already_selected_junction_curve() {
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
                &mut || 0.25,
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
            .update(&graph, 1. / 60., &mut input, &mut || 0.25)
            .unwrap()
            .is_empty()
    );
    let c = &traffic.agents()[0].vehicle().car;
    assert!((initial[0] - p.x).hypot(initial[1] - p.y) < 1e-9);
    // The first completed position still matches the rejected live step.
    assert!((c.x + 4432.191274420421).hypot(c.y - 2242.558872108835) < 1e-9);
    assert!((c.speed() - 3.05).abs() < 1e-9);
    assert!(sop_core::play::native_car::readiness_region(c, 0.05).is_ok());
}
