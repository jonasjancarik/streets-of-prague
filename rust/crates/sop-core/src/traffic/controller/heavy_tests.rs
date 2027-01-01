use super::*;

#[test]
#[ignore = "requires surveyed beta SOP_ACTUAL_PRAHA"]
fn karmelitska_minibus_keeps_a_continuous_reference_across_the_whole_connector() {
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
    // R1186A line 194. The last part of the old connector doubled
    // back, moving the centre at 294 m/s near station 55.46. Follow
    // both axles from the approach until well onto the outgoing road.
    let mut before = heavy_centre(&route, route.lookahead(0.).p, reference);
    let speed = 7.86;
    for _ in 0..490 {
        assert!(!external_motion::folded_reference(&route, reference, speed));
        let p = route.advance(&graph, speed / 60., &mut choice).unwrap();
        let now = heavy_centre(&route, p, reference);
        let step = (now.0 - before.0).hypot(now.1 - before.1);
        assert!(step * 60. < 1.2 * speed, "centre speed {}", step * 60.);
        assert!((now.2 - before.2).cos() > 0.99);
        before = now;
    }
    assert_eq!(route.head().raw().id, "1307142674>4987281921>0");
}

#[test]
fn the_initial_heading_uses_the_same_axle_chord_as_the_centre() {
    // At a bend the back of a long vehicle is on the approach and
    // the front is already turning. A tangent at the rear alone
    // leaves the nose more than a metre outside the intended path.
    let mut graph = DriveGraph::default();
    let pts = [[0., 0.], [20., 0.], [23., 3.], [23., 20.]];
    let street = serde_json::from_value(serde_json::json!({
        "id":"a>b>0","u":"a","v":"b","hw":"residential","oneway":true,
        "width":3.5,"pts":pts,"sourceLane":{"path":pts,"middle":0.,"offset":0.,"speed":8.}
    }))
    .unwrap();
    let _batch = graph.add_batch(vec![street]).unwrap();
    let mut choice = RouteChoice {
        random: &mut || 0.5,
        pick: None,
    };
    let route = Route::new(
        &graph,
        graph.edges()[0].clone(),
        19.,
        &mut choice,
        RouteOptions {
            main: true,
            lean: false,
        },
        SearchLimits::default(),
    )
    .unwrap();
    let p = route.lookahead(0.).p;
    for class in [
        FourWheelClass::Garbage,
        FourWheelClass::Bus,
        FourWheelClass::Minibus,
    ] {
        let mut car = Car::from_profile(
            crate::vehicle::profile(class, None).unwrap(),
            p.x,
            p.y,
            p.ang,
        )
        .unwrap();
        let reference = external_motion::heavy_reference(&car).unwrap();
        let f = route.lookahead(reference.wheelbase).p;
        let heading = (f.y - p.y).atan2(f.x - p.x);
        assert!(turn_of(p.ang, heading) > 0.4);
        initialise_heavy_centre(&mut car, &route);
        assert!(turn_of(car.h, heading).abs() < 1e-8);
        let x = car.x - car.h.cos() * reference.centre_offset;
        let y = car.y - car.h.sin() * reference.centre_offset;
        assert!((x - p.x).hypot(y - p.y) < 1e-8);
    }
}

#[test]
fn an_existing_fold_in_a_surveyed_lane_still_requires_the_early_handoff() {
    // A bend inside a lane never passes through the junction builder.
    // Preserve the last continuous tick even if the survey itself folds.
    let mut graph = DriveGraph::default();
    let pts = [[0., 0.], [30., 0.], [30., 1.], [8., 1.]];
    let street = serde_json::from_value(serde_json::json!({
        "id":"a>b>0", "u":"a", "v":"b", "hw":"residential", "oneway":true,
        "width":3.5, "pts":pts, "sourceLane":{"path":pts, "middle":0., "offset":0., "speed":8.}
    })).unwrap();
    let _batch = graph.add_batch(vec![street]).unwrap();
    let mut choice = RouteChoice { random: &mut || 0.5, pick: None };
    let mut route = Route::new(&graph, graph.edges()[0].clone(), 25., &mut choice,
        RouteOptions { main: true, lean: false }, SearchLimits::default()).unwrap();
    let car = Car::from_profile(crate::vehicle::profile(FourWheelClass::Minibus,None).unwrap(),0.,0.,0.).unwrap();
    let reference = external_motion::heavy_reference(&car).unwrap();
    assert!(!external_motion::folded_reference(&route, reference, 7.86));
    // At 25.97 m the chord is still longer than half a wheelbase,
    // but will cross that threshold on the following simulation tick.
    route.advance(&graph, 0.97, &mut choice).unwrap();
    assert!(external_motion::folded_reference(&route, reference, 7.86));
    let before = heavy_centre(&route, route.lookahead(0.).p, reference);
    let p = route.advance(&graph, 7.86 / 60., &mut choice).unwrap();
    let after = heavy_centre(&route, p, reference);
    assert!((after.0 - before.0).hypot(after.1 - before.1) > 0.6);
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
