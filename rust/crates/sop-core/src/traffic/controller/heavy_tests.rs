use super::*;

#[test]
#[ignore = "requires surveyed beta SOP_ACTUAL_PRAHA"]
fn karmelitska_minibus_transfers_before_source_centre_reversal() {
    let path = std::path::PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap());
    let tile: serde_json::Value = serde_json::from_slice(
        &std::fs::read(path.join("tiles/51_64.json")).unwrap()
    ).unwrap();
    let mut graph = DriveGraph::default();
    let streets: Vec<crate::network::RawStreetEdge> =
        serde_json::from_value(tile["drive"].clone()).unwrap();
    let _batch = graph.add_batch(streets.into_iter().filter(|e|
        matches!(e.id.as_str(), "21711415>1307142674>0" | "1307142674>4987281921>0")
    ).collect()).unwrap();
    let edge = graph.edges().iter().find(|e| e.raw().id == "21711415>1307142674>0").unwrap();
    let mut choice = RouteChoice { random: &mut || 0.5, pick: None };
    let mut route = Route::new(&graph, edge.clone(), 0., &mut choice,
        RouteOptions { main: true, lean: false }, SearchLimits::default()).unwrap();
    let car = Car::from_profile(crate::vehicle::profile(FourWheelClass::Minibus,None).unwrap(),0.,0.,0.).unwrap();
    let reference = external_motion::heavy_reference(&car).unwrap();
    assert!(!external_motion::folded_reference(&route, reference, 7.95));
    // R1186A line 194, using the surveyed lanes and ce295e034 Route.
    // The full-speed centre calculation below is diagnostic only.
    let p = route.advance(&graph, 55.460867296652964, &mut choice).unwrap();
    let (x,y,_) = heavy_centre(&route,p,reference);
    assert!((x+4430.275934681258).hypot(y-3077.041191046414) < 1e-7);
    assert!(external_motion::folded_reference(&route, reference, 7.84));
    let p = route.advance(&graph, 7.86/60., &mut choice).unwrap();
    let (nx,ny,_) = heavy_centre(&route,p,reference);
    assert!(((nx-x).hypot(ny-y)*60. - 294.29766802550125).abs() < 1e-6);
}

fn actual_graph(tile: &str) -> DriveGraph {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../public/data/praha_now/tiles/{tile}.json"));
    let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    graph
}
fn spawn(graph: &DriveGraph, kind: &str) -> (Traffic, CityIds, CityActorId) {
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(graph, ids.clone(), TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(graph, ControllerLimits::default())
        .unwrap();
    let sampler = SpawnSampler::new(
        graph,
        vec![
            graph
                .edges()
                .iter()
                .find(|e| e.path().length() >= 12.)
                .unwrap()
                .clone(),
        ],
        SpawnKind::Explicit(kind.into()),
    )
    .unwrap();
    let actor = match traffic
        .spawn(
            graph,
            &sampler,
            &mut || 0.25,
            &mut |_, _, _| true,
            &mut |_| true,
        )
        .unwrap()
    {
        SpawnOutcome::Spawned(id) => id,
        other => panic!("actual Source heavy constructor: {other:?}"),
    };
    (traffic, ids, actor)
}

#[test]
fn actual_source_heavy_acceleration_reference_and_forbidden_head_retirement() {
    let graph = actual_graph("0_68");
    assert!(graph.edges().iter().all(|e| lorry_road(e)));
    for (kind, wheelbase) in [("truck", 4.6), ("artic", 9.), ("garbage", 4.6)] {
        let (mut traffic, ids, actor) = spawn(&graph, kind);
        let a = &traffic.agents[0];
        let rear = a.route.lookahead(0.).p;
        let front = a.route.lookahead(wheelbase).p;
        let angle = if (front.x-rear.x).hypot(front.y-rear.y) > wheelbase/2. {
            (front.y-rear.y).atan2(front.x-rear.x)
        } else { rear.ang };
        let initial = [a.vehicle.car.x, a.vehicle.car.y];
        assert!((initial[0]-rear.x-angle.cos()*wheelbase*0.42).hypot(initial[1]-rear.y-angle.sin()*wheelbase*0.42) < 1e-9, "{kind} birth centre");
        let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
        let mut red = |_: &Route, _, _| {
            Ok(SignalAhead {
                distance: 0.,
                held: true,
            })
        };
        let mut input = ControllerInputs {
            near: &mut near,
            parked_cars:None, external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Query(&mut red),
        };
        for step in 0..200 {
            assert!(
                traffic
                    .update(&graph, 1. / 60., &mut input, &mut || 0.25)
                    .unwrap()
                    .is_empty()
            );
            if step == 0 {
                let c = &traffic.agents[0].vehicle.car;
                assert!((c.x-initial[0]).hypot(c.y-initial[1]) < 0.5, "{kind} first-tick displacement");
            }
        }
        assert_eq!(traffic.agents[0].speed, 0.);
        input.signals = SignalProvider::Absent;
        assert!(
            traffic
                .update(&graph, 1. / 60., &mut input, &mut || 0.25)
                .unwrap()
                .is_empty()
        );
        let a = &traffic.agents[0];
        assert!(
            (a.speed - 1.2 / 60.).abs() < 1e-10,
            "{kind}: genuine heavy Source acceleration"
        );
        let p = a.route.legs()[0].path().at(a.route.station());
        let f = a.route.lookahead(wheelbase).p;
        let angle = if (f.x - p.x).hypot(f.y - p.y) > wheelbase / 2. {
            (f.y - p.y).atan2(f.x - p.x)
        } else {
            p.ang
        };
        assert!(
            (a.vehicle.car.x - p.x - angle.cos() * wheelbase * 0.42)
                .hypot(a.vehicle.car.y - p.y - angle.sin() * wheelbase * 0.42)
                < 0.01,
            "{kind}: Source body centre must use its real route reference"
        );
        let preview = a.route.lookahead(2. + a.speed * 0.4 + wheelbase * 0.42).p;
        let intent = a.motion_intent();
        assert!((intent.target[0] - preview.x).hypot(intent.target[1] - preview.y) < 0.01);
        assert!(ids.is_live(actor));
    }
    // Both genuine service profiles omit Source Traffic's wheelbase. Its 6m
    // fallback must not become the unrelated 7.2/4.5m physical axle spans.
    // This does not bypass their separate scheduled-service admission owner.
    for class in [FourWheelClass::Bus, FourWheelClass::Minibus] {
        let car =
            Car::from_profile(crate::vehicle::profile(class, None).unwrap(), 0., 0., 0.).unwrap();
        let physical = car.four_wheel().unwrap().axles;
        let reference = external_motion::heavy_reference(&car).unwrap();
        assert_eq!(reference.wheelbase, 6.);
        assert!((physical.front - physical.rear - reference.wheelbase).abs() > 1.);
        assert_eq!(reference.centre_offset, 6. * 0.42);
    }
    // Same real Source constructor/route on an actual central residential road.
    // Source's lorry fallback rule retires Truck/Artic, and explicitly exempts Garbage.
    let graph = actual_graph("51_60");
    assert!(!lorry_road(&graph.edges()[0]));
    for kind in ["truck", "artic", "garbage"] {
        let (mut traffic, ids, actor) = spawn(&graph, kind);
        let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
        let mut input = ControllerInputs {
            near: &mut near,
            parked_cars:None, external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Absent,
        };
        let events = traffic
            .update(&graph, 1. / 60., &mut input, &mut || 0.25)
            .unwrap();
        if kind == "garbage" {
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e,TrafficEvent::Retired{actor:id} if *id==actor))
            );
            assert!(ids.is_live(actor));
        } else {
            assert!(matches!(events,[TrafficEvent::Retired{actor:id}] if *id==actor));
            assert!(!ids.is_live(actor));
            assert!(traffic.agents.is_empty());
            assert!(
                traffic
                    .update(&graph, 1. / 60., &mut input, &mut || panic!(
                        "retired Source must not draw again"
                    ))
                    .unwrap()
                    .is_empty()
            );
        }
    }
}
