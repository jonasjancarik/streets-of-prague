use super::*;

#[test]
fn collection_truck_uses_a_straight_exit_only_for_a_tight_turn() {
    let edge = |u: i32, v: i32, end: [f64; 2], width: f64, hw: &str| {
        serde_json::from_value::<RawStreetEdge>(serde_json::json!({
            "id":format!("{u}>{v}"), "u":u.to_string(), "v":v.to_string(),
            "name": if v == 5 { "Side" } else { "Main" },
            "hw":hw, "lanes":1, "oneway":true, "width":width,
            "pts":[[u * 30, 0], end]
        })).unwrap()
    };
    let right = [120., -8.];
    let back = [112., -5.7]; // Táboritská at the end of the divided road
    for (end, width, oneway, exit, expected) in [
        (back, 10., true, Some("residential"), "4>6"),
        (back, 10., true, None, "4>5"),
        (right, 3.75, true, Some("residential"), "4>6"),
        (right, 6., true, Some("residential"), "4>5"),
        (right, 3.75, true, Some("busway"), "4>5"),
        (right, 3.75, true, None, "4>5"),
        // A narrow two-way street can have just a single traffic
        // lane between the kerbs, as at Malostranské nábřeží.
        (right, 3.75, false, Some("residential"), "4>6"),
        (right, 6., false, Some("residential"), "4>5"),
        (right, 3.75, false, None, "4>5"),
        // A long block does not make the entrance wider. With a
        // shallower turn the original draw remains feasible.
        ([120., -100.], 3.75, true, Some("residential"), "4>6"),
        ([120., -100.], 4.5, true, Some("residential"), "4>5"),
        ([180., -80.], 3.75, true, Some("residential"), "4>5"),
        ([120., -100.], 3.75, true, Some("busway"), "4>5"),
        ([120., -100.], 3.75, true, None, "4>5"),
    ] {
        let mut roads: Vec<_> = (0..4).map(|i| {
            edge(i, i + 1, [((i + 1) * 30) as f64, 0.], 5., "residential")
        }).collect();
        let mut turn = edge(4, 5, end, width, "residential");
        turn.oneway = oneway;
        roads.push(turn);
        if let Some(hw) = exit {
            roads.push(edge(4, 6, [150., 0.], 5., hw));
        }
        let mut graph = DriveGraph::default();
        let _batch = graph.add_batch(roads).unwrap();
        // Exercise both initial choice and extending a round already in motion.
        for start in [0, 3] {
            let mut draws = 0;
            let mut draw = || { draws += 1; 0.1 };
            let mut route = refuse::new_route(&graph, graph.edges()[start].clone(), 0., &mut draw).unwrap();
            refuse::advance(&mut route, &graph, 1_000., &mut draw).unwrap();
            assert_eq!(route.head().raw().id, expected);
            assert_eq!(draws, 4 - start);
        }
    }
}

#[test]
fn short_offset_connector_keeps_only_usable_local_alternatives() {
    // At Opletalova the approach between the two junction nodes is only
    // 1.24 m. The trimmed right turn points behind both road tangents.
    let road = |a: i32, b: i32, hw: &str, from: [f64; 2], to: [f64; 2]| {
        serde_json::from_value::<RawStreetEdge>(serde_json::json!({
            "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(),
            "hw":hw, "lanes":1, "oneway":true, "width":6., "pts":[from,to]
        })).unwrap()
    };
    for (alternative, selected) in [(None, "1>2"), (Some("busway"), "1>2"), (Some("residential"), "1>3")] {
        let mut edges = vec![
            road(0, 1, "tertiary", [-2217.82, 2953.94], [-2218.39, 2952.84]),
            road(1, 2, "residential", [-2212.82, 2956.11], [-2242.97, 2955.27]),
        ];
        if let Some(hw) = alternative {
            edges.push(road(1, 3, hw, [-2210.37, 2946.69], [-2235.52, 2923.71]));
        }
        let mut g = DriveGraph::default();
        let tile = g.add_batch(edges).unwrap();
        let head = &tile.edges()[0];
        assert!(crate::network::folds_back(head, &tile.edges()[1]));
        let next = |lean| g.next_edge(head, 0.01, false, lean).unwrap().unwrap();
        assert_eq!(next(false).raw().id, "1>2");
        assert_eq!(next(true).raw().id, selected);
        let route = refuse::new_route(&g, head.clone(), 0., &mut || 0.01).unwrap();
        assert_eq!(route.legs()[2].edge().unwrap().raw().id, selected);
    }
}

#[test]
fn collection_round_checks_the_shared_return_lane_when_extending() {
    struct Track;
    impl crate::play::Ground for Track {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn crossing_rail(&self, x: f64, _: f64, _: i32, along: [f64; 2]) -> bool {
            x > 140. && along[1].abs() > 0.9
        }
    }

    let edge = |u: i32, v: i32, end: [i32; 2], hw: &str| {
        serde_json::from_value::<RawStreetEdge>(serde_json::json!({
            "id":format!("{u}>{v}"), "u":u.to_string(), "v":v.to_string(),
            "hw":hw, "lanes":2, "width":8., "pts":[[u * 30, 0], end]
        })).unwrap()
    };
    for exit in [None, Some("busway"), Some("residential")] {
        let mut roads: Vec<_> = (0..5).map(|i| {
            edge(i, i + 1, [(i + 1) * 30, 0], "residential")
        }).collect();
        roads.push(edge(5, 4, [120, 0], "residential"));
        if let Some(hw) = exit {
            roads.push(edge(4, 6, [150, 30], hw));
        }
        let mut graph = DriveGraph::default();
        let streets = graph.add_batch(roads).unwrap();
        for shared in [false, true] {
            if shared { streets.record_shared_lanes(&Track); }
            for start in [0, 3] {
                let mut draw = || 0.1;
                let mut route = refuse::new_route(&graph, graph.edges()[start].clone(), 0., &mut draw).unwrap();
                // From edge 0 the fork lies beyond the initial four edges.
                if start == 0 { refuse::advance(&mut route, &graph, 36., &mut draw).unwrap(); }
                let exit_leg = route.legs().iter().filter_map(|l| l.edge())
                    .find(|e| e.raw().u == "4").unwrap();
                let divert = shared && exit == Some("residential");
                assert_eq!(exit_leg.raw().id, if divert { "4>6" } else { "4>5" });
            }
        }
    }
}

#[test]
fn jana_zelivskeho_collection_round_leaves_the_reserved_tracks_to_buses() {
    // At Jeseniova the northbound collection truck and the southbound
    // 133 met on the adjacent reserved tracks. Use the actual fork.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/data/praha_now/tiles/70_64.json");
    let tile: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let streets: Vec<RawStreetEdge> = serde_json::from_value(tile["drive"].clone()).unwrap();
    let approach = "10567878472>11267251944>0";
    let lanes = ["11267251944>10567878473>0", "11267251944>4142343071>0"];
    for parallel in [false, true] {
        let mut g = DriveGraph::default();
        let _batch = g.add_batch(streets.iter().filter(|e| {
            e.id == approach || e.id == lanes[1] || parallel && e.id == lanes[0]
        }).cloned().collect()).unwrap();
        let edge = |id: &str| g.edges().iter().find(|e| e.raw().id == id).unwrap();
        let busway = edge(lanes[1]);
        assert!(busway.path().length() > 100.);
        let at = crate::network::project(busway.path(), 242.73, 3188.56, 0., busway.path().length());
        assert!(at.d < 0.3);
        assert!(!crate::refuse::street(&busway.raw().hw, false, false));
        if !parallel {
            let bus = g.next_edge(edge(approach), 0.99, true, true).unwrap().unwrap();
            assert_eq!(bus.raw().id, lanes[1]);
        }
        for sample in [0., 0.25, 0.99] {
            let mut draws = 0;
            let mut draw = || { draws += 1; sample };
            let mut route = refuse::new_route(&g, edge(approach).clone(), 0., &mut draw).unwrap();
            refuse::advance(&mut route, &g, 300., &mut draw).unwrap();
            assert_eq!(route.head().raw().id, if parallel { lanes[0] } else { approach });
            assert_eq!(draws, 1);
        }
    }
}

fn actual() -> (DriveGraph, DriveBatch, CityIds, Traffic, RefuseCart) {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph = DriveGraph::default();
    let batch = graph
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    let sampler = SpawnSampler::new(
        &graph,
        vec![graph.edges()[0].clone()],
        SpawnKind::Explicit("garbage".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(id) = traffic
        .spawn(
            &graph,
            &sampler,
            &mut || 0.5,
            &mut |_, _, _| true,
            &mut |_| true,
        )
        .unwrap()
    else {
        panic!("actual Garbage constructor")
    };
    let token = traffic.configure_refuse(id).unwrap();
    (graph, batch, ids, traffic, token)
}
#[test]
fn actual_garbage_round_flags_cab_proof_and_namespace_survive_same_body_transfer() {
    let (graph, _batch, ids, mut traffic, token) = actual();
    let id = token.id();
    let frame = traffic.refuse_frame(&token).unwrap();
    let cart = crate::refuse::Cart::from_car(id, &frame.car.car).unwrap();
    let mut draws = 0;
    let round = crate::refuse::Round::new(cart, 40, &mut || {
        draws += 1;
        0.5
    })
    .unwrap();
    assert_eq!(draws, 3);
    assert_eq!(round.crew.map(|m| m.logical_id), [40, 41]);
    assert!(round.lit());
    let edge = frame.route.legs().front().unwrap().edge().unwrap().clone();
    let station = frame.route.station();
    assert!(!frame.car.car.working);
    assert!(frame.car.car.bin_round);
    assert!(frame.car.requires_traffic_body());
    assert!(!frame.car.has_empty_cabin());
    traffic.stop_refuse(&graph, &token, edge, station).unwrap();
    traffic.work_refuse(&token).unwrap();
    assert!(traffic.refuse_frame(&token).unwrap().car.car.working);
    assert!(traffic.refuse_frame(&token).unwrap().car.requires_traffic_body());
    assert_eq!(traffic.refuse_frame(&token).unwrap().speed, 0.);
    traffic.resume_refuse(&token).unwrap();
    assert!(!traffic.refuse_frame(&token).unwrap().car.car.working);
    let (vehicle, driver) = traffic.take_refuse(&token).unwrap();
    assert!(traffic.refuse_frame(&token).is_none());
    assert_eq!(vehicle.id(), id);
    assert!(vehicle.pending_refuse_driver());
    assert!(!vehicle.has_empty_cabin());
    assert!(!vehicle.car.bin_round);
    assert!(!vehicle.requires_traffic_body());
    assert!(!vehicle.car.working);
    assert!(ids.is_live(id));
    let (car, support, mut owner) = vehicle.into_parts();
    let physical = car.physical.is_some();
    owner.release_refuse_driver(driver).unwrap();
    let vehicle = owner.join(car, support);
    assert!(vehicle.has_empty_cabin());
    assert!(vehicle.source_refuse_driver_released());
    assert_eq!(vehicle.id(), id);
    assert_eq!(vehicle.car.physical.is_some(), physical);
    drop(vehicle);
    assert!(!ids.is_live(id));
    // Equal encoded IDs in another scene cannot release this pending cabin.
    let (_g1, _b1, _i1, mut a, ta) = actual();
    let (_g2, _b2, _i2, mut b, tb) = actual();
    assert_eq!(ta.id(), tb.id());
    let (_av, foreign) = a.take_refuse(&ta).unwrap();
    let (bv, _right) = b.take_refuse(&tb).unwrap();
    let (_c, _s, mut owner) = bv.into_parts();
    assert!(owner.release_refuse_driver(foreign).is_err());
}

#[test]
fn actual_staged_garbage_keeps_constructor_rng_car_scope_and_cancel_credit() {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph = DriveGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    let sampler = SpawnSampler::new(
        &graph,
        vec![graph.edges()[0].clone()],
        SpawnKind::Explicit("garbage".into()),
    )
    .unwrap();
    let mut draws=0;
    let mut cursor=SpawnCursor::new(&graph,&sampler);
    let held=traffic.advance_candidate(&graph,&sampler,&mut cursor,&mut ||{draws+=1;0.5},&mut |_,_,_|Ok(None)).unwrap();
    let SpawnProgress::Waiting(chosen)=held else{panic!("actual selected Source support hold")};
    let consumed=draws;
    for _ in 0..3 {
        assert!(matches!(traffic.advance_candidate(&graph,&sampler,&mut cursor,&mut ||panic!("held candidate must not redraw"),&mut |point,_,_|{assert_eq!(point,chosen);Ok(None)}).unwrap(),SpawnProgress::Waiting(point) if point==chosen));
    }
    let SpawnProgress::Ready(candidate)=traffic.advance_candidate(&graph,&sampler,&mut cursor,&mut ||{draws+=1;0.5},&mut |point,_,_|{assert_eq!(point,chosen);Ok(Some(true))}).unwrap()else{panic!("same actual Source candidate")};
    // ce295e034 Traffic.spawn draws edge and station before avoid.
    // Once support arrives Route.extend chooses b, c and d on this graph.
    assert_eq!(consumed, 2);
    assert_eq!(draws, consumed + 3);
    let mut synchronous_draws=0;
    let synchronous=traffic.prepare_candidate(&graph,&sampler,&mut ||{synchronous_draws+=1;0.5},&mut |_,_,_|true).unwrap().unwrap();
    assert!(Arc::ptr_eq(candidate.edge(),synchronous.edge()));assert_eq!(candidate.station(),synchronous.station());assert_eq!(candidate.kind(),synchronous.kind());assert_eq!(draws,synchronous_draws);
    assert!(traffic.advance_candidate(&graph,&sampler,&mut cursor,&mut ||panic!("consumed cursor"),&mut |_,_,_|Ok(Some(true))).is_err());
    let foreign=SpawnSampler::new(&graph,vec![graph.edges()[0].clone()],SpawnKind::Explicit("garbage".into())).unwrap();
    let mut cancelled=SpawnCursor::new(&graph,&sampler);assert!(traffic.advance_candidate(&graph,&foreign,&mut cancelled,&mut ||panic!("foreign sampler cannot draw"),&mut |_,_,_|Ok(Some(true))).is_err());
    drop(cancelled);drop(synchronous);

    let RefuseConstruction::Blocked { candidate, gate } = traffic
        .stage_refuse(&graph, candidate, &mut |_| false, &mut || {
            panic!("Source constructor before readiness")
        })
        .unwrap()
    else {
        panic!("body gate")
    };
    assert_eq!(gate, AdmissionGate::BodyNotReady);
    assert_eq!(ids.available(), 1024);
    let RefuseConstruction::Ready(staged) = traffic
        .stage_refuse(&graph, candidate, &mut |_| true, &mut || 0.5)
        .unwrap()
    else {
        panic!("actual source staged car")
    };
    let id = staged.vehicle().id();
    let pose = [
        staged.vehicle().car.x,
        staged.vehicle().car.y,
        staged.vehicle().car.h,
    ];
    assert_eq!(staged.vehicle().paint(), "#e8701e");
    assert!(staged.vehicle().car.bin_round);
    assert!(traffic.agents().is_empty());
    assert_eq!(ids.available(), 1023);
    let foreign = CityIds::new(graph.budget(), 1024).unwrap();
    let mut other = Traffic::new(&graph, foreign, TrafficLimits::default()).unwrap();
    let error = other.publish_refuse(&graph, staged).unwrap_err();
    assert!(traffic.agents().is_empty());
    assert!(ids.is_live(id));
    let mut staged = error.staged;
    staged.defer_first_physical_step();
    let token = traffic.publish_refuse(&graph, staged).unwrap();
    assert_eq!(token.id(), id);
    assert_eq!(traffic.agents().len(), 1);
    let actual = traffic.refuse_frame(&token).unwrap();
    assert_eq!([actual.car.car.x, actual.car.car.y, actual.car.car.h], pose);
    // Actual late birth runs the same Source controller and notice draws once,
    // while no already-solved body displacement or external receipt is invented.
    let station = actual.route.station();
    let before = {
        let c = &actual.car.car;
        [c.x, c.y, c.h, c.vx, c.vy, c.w]
    };
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    let (_baseline_graph, _baseline_batch, _baseline_ids, mut baseline, baseline_token) =
        self::actual();
    baseline
        .prepare_controller(&_baseline_graph, ControllerLimits::default())
        .unwrap();
    let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
    let mut inputs = ControllerInputs {
        near: &mut near,
        parked_cars:None, external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    let mut draws = 0;
    assert!(traffic.agents[0].refuse.as_ref().unwrap().birth_step);
    assert!(traffic.agents[0].vehicle.requires_traffic_body());
    traffic
        .update_guarded(
            &graph,
            1. / 60.,
            &mut inputs,
            &mut || {
                draws += 1;
                0.5
            },
            &mut |_| true,
        )
        .unwrap();
    let mut baseline_draws = 0;
    baseline
        .update_guarded(
            &_baseline_graph,
            1. / 60.,
            &mut inputs,
            &mut || {
                baseline_draws += 1;
                0.5
            },
            &mut |_| true,
        )
        .unwrap();
    assert!(draws > 0);
    assert_eq!(draws, baseline_draws);
    let a = &traffic.agents[0];
    let b = &baseline.agents[0];
    assert_eq!(a.notice, b.notice);
    assert_eq!(
        (a.speed, a.jam, a.stuck, a.ignore, a.off, a.off_v),
        (b.speed, b.jam, b.stuck, b.ignore, b.off, b.off_v)
    );
    let c = &a.vehicle.car;
    assert_eq!([c.x, c.y, c.h, c.vx, c.vy, c.w], before);
    assert!(c.external_motion.is_none());
    assert_eq!(a.route.station(), station);
    assert!(!a.refuse.as_ref().unwrap().birth_step);
    assert_eq!(a.motion_intent().speed, a.speed);
    assert!(a.motion_intent().speed > 0.);
    assert!(
        baseline
            .refuse_frame(&baseline_token)
            .unwrap()
            .route
            .station()
            > station
    );
    traffic
        .update_guarded(&graph, 1. / 60., &mut inputs, &mut || 0.5, &mut |_| true)
        .unwrap();
    assert!(traffic.refuse_frame(&token).unwrap().route.station() > station);
    drop(traffic);
    assert!(!ids.is_live(id));
    let mut t = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    let candidate = t
        .prepare_candidate(&graph, &sampler, &mut || 0.5, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let RefuseConstruction::Ready(staged) = t
        .stage_refuse(&graph, candidate, &mut |_| true, &mut || 0.5)
        .unwrap()
    else {
        panic!("Source staged reset")
    };
    let id = staged.vehicle().id();
    drop(staged);
    assert!(!ids.is_live(id));
    assert!(t.agents().is_empty());
    assert_eq!(ids.available(), 1024);
}
