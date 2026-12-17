//! A graph, catalogue and timetable test. No world publication, placement,
//! contact or playable ride is certified by this test.
#[allow(dead_code)]
#[path = "../src/native_bus_board.rs"]
mod board;
#[allow(dead_code)]
#[path = "../src/native_departures.rs"]
mod departures;
use sop_core::{buses::Starts, city_identity::CityIds, network::DriveGraph, traffic::Traffic};
use sop_world::{
    MapIndex,
    bus_service::Prepared,
    navigation::Input,
    streaming::{Coverage, NearbyTiles},
    timetables::buses::{Stops, pilot::Pilot},
};
use std::{fs, path::PathBuf, sync::Arc};

#[test]
#[ignore = "requires complete PID edition and actual Praha roads"]
fn initial_bus_attempts_match_source_traffic_before_ordinary_cars() {
    // src/traffic.ts Traffic.buses, same 330 m ordered edges and distance
    // filter. No synthetic stops, departure injection or body placement.
    // Source addBus puts car.xy at the sampled lane. Its first update
    // uses the centre 0.42 wheelbases ahead. Native must publish the
    // latter to physics from birth. Check both Source coordinates.
    let andel = [-4497.938343394872, 1318.0359846704682];
    let lidicka = [-4067.087063042185, 1440.1374726324439];
    for (point, lanes, skip, cursor, expected) in [
        (lidicka, 330, 30416, [30452,30488,30524], [None,None,None]),
        (andel, 359, 0, [25,61,95], [
            Some(("167",6833.645920295313,-4778.707899429823,1349.5757806160914,-4776.261982450603,1348.969241144363)),
            None,
            Some(("232",3897.323348922127,-4375.25187377456,1055.643503374,-4372.780698754724,1056.137157120402)),
        ]),
        (andel, 359, 30416, [30420,30443,30469], [
            Some(("191",15165.05875542895,-4462.1148006263065,1091.575364381532,-4461.711368450163,1089.087867149523)),
            Some(("191",235.2324958765676,-4468.941417899608,1157.9811845686831,-4469.37575875721,1160.4634714214496)),
            Some(("167",206.29784562210952,-4463.959520094068,1129.4803089528837,-4464.393432132705,1131.962670800545)),
        ]),
    ] {
        let source = PathBuf::from(std::env::var_os("SOP_TEST_PID").unwrap());
        let root = PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap());
        let index = Arc::new(MapIndex::decode(&fs::read(root.join("index.json")).unwrap()).unwrap());
        let mut graph = DriveGraph::default();
        let service = Prepared::prepare(
            index.clone(), &graph, &fs::read(source.join("buses.json")).unwrap(), &|| false,
        ).unwrap();
        let mut nearby = NearbyTiles::new(128).unwrap();
        Coverage::new(&index).around(point, 330., &mut nearby).unwrap();
        let mut roads = Vec::new();
        let mut edges = Vec::new();
        for &(_, tile) in nearby.entries() {
            let bytes = fs::read(root.join(format!("tiles/{}_{}.json", tile.0, tile.1))).unwrap();
            let data = Input::prepare_metadata(&index, tile, &bytes, &|| false).unwrap();
            let batch = graph.add_batch(data.drive).unwrap();
            edges.extend(batch.edges().iter().cloned());
            roads.push(batch);
        }
        assert_eq!(edges.len(), lanes);
        let ambient: Vec<_> = service.lines.iter().filter(|l| l.reference != "227").cloned().collect();
        let starts = Starts::prepare(&graph, &ambient, &edges).unwrap();
        let ids = CityIds::new(graph.budget(), 1024).unwrap();
        let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
        traffic.prepare_controller(&graph, Default::default()).unwrap();
        traffic.prepare_buses(&graph).unwrap();
        let mut rng = sop_core::random::SessionRandom::default();
        for _ in 0..skip { rng.draw(); }
        // Compare a permanently obstructed lane with the identical decision
        // made after its support arrived. Both exhaust just twelve attempts.
        let mut immediate=rng;
        let mut held=rng;
        let mut left=12;
        let mut total=12;
        let mut lanes=Vec::new();
        assert!(starts.random_admitted(&graph,&mut ||immediate.draw(),&mut |_,_|true,
            &mut |_,_|false,&mut total,&mut |_,p|{lanes.push(p);false}).unwrap().is_none());
        let mut resumed=Vec::new();
        while let Some(p)=starts.random_admitted(&graph,&mut ||held.draw(),&mut |_,_|true,
            &mut |_,_|false,&mut left,&mut |_,_|true).unwrap(){
            let at=p.edge.path().at(p.station);
            resumed.push([at.x,at.y]);
        }
        assert!(!lanes.is_empty());
        assert_eq!(lanes,resumed);
        assert_eq!((total,left,immediate.draws()),(0,0,held.draws()));
        for (want, draws) in expected.into_iter().zip(cursor) {
            let start = starts.random(&graph, &mut || rng.draw(), &mut |x,y| {
                let d = (x-point[0]).hypot(y-point[1]);
                d > 25. && d < 330. && !traffic.agents().iter().any(|a| {
                    let [cx,cy] = a.spawn_spacing_point(true);
                    (cx-x).hypot(cy-y) < 20.
                })
            }, &mut |line, along| traffic.agents().iter().filter_map(|a|a.bus()).any(|r| {
                r.line.reference == line.reference && r.line.destination == line.destination && (r.along - along).abs() < 400.
            })).unwrap();
            assert_eq!(start.is_some(), want.is_some());
            if let Some((reference, along, x, y, cx, cy)) = want {
                let selected = start.as_ref().unwrap();
                let p = selected.edge.path().at(selected.station);
                assert!((p.x-x).hypot(p.y-y) < 1e-8);
                let id = traffic.add_bus(&graph, start.unwrap(), &mut ||rng.draw()).unwrap();
                let a = traffic.bus_agent(id).unwrap();
                let run = a.bus().unwrap();
                let [sx,sy] = a.spawn_spacing_point(true);
                assert!((sx-x).hypot(sy-y) < 1e-8);
                assert_eq!(a.spawn_spacing_point(false), [a.vehicle().car.x, a.vehicle().car.y]);
                assert_eq!(run.line.reference, reference);
                assert!((run.along-along).abs() < 1e-8);
                assert!((a.vehicle().car.x-cx).hypot(a.vehicle().car.y-cy) < 1e-8);
            }
            assert_eq!(rng.draws(), draws);
        }
        assert_eq!(ids.available()+traffic.agents().len(),1024);
    }
}

#[test]
#[ignore = "requires complete PID edition and actual Praha roads"]
fn andel_waiting_search_matches_source_bus_at_in_both_directions() {
    let source = PathBuf::from(std::env::var_os("SOP_TEST_PID").unwrap());
    let root = PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap());
    let index = Arc::new(MapIndex::decode(&fs::read(root.join("index.json")).unwrap()).unwrap());
    let mut graph = DriveGraph::default();
    let service = Prepared::prepare(
        index.clone(), &graph, &fs::read(source.join("buses.json")).unwrap(), &|| false,
    ).unwrap();
    // src/buses.ts busAt on the same roads with only lifeSpots' distance
    // filter. This isolates road selection from live visibility and support.
    let mut cases = 0;
    for line in service.lines.iter().filter(|l| l.reference == "123") {
        let i = line.stops.iter().position(|s| s.name == "Anděl").unwrap();
        let player = line.path.at(line.stops[i].along);
        let mut rng = sop_core::random::SessionRandom::default();
        rng.draw();
        let (along, p, radius) = board::waiting_roads(line, i, 220. + rng.draw() * 180.);
        let mut nearby = NearbyTiles::new(128).unwrap();
        Coverage::new(&index).around(p, radius, &mut nearby).unwrap();
        let mut roads = Vec::new();
        let mut edges = Vec::new();
        for &(_, tile) in nearby.entries() {
            let bytes = fs::read(root.join(format!("tiles/{}_{}.json", tile.0, tile.1))).unwrap();
            let data = Input::prepare_metadata(&index, tile, &bytes, &|| false).unwrap();
            let batch = graph.add_batch(data.drive).unwrap();
            edges.extend(batch.edges().iter().cloned());
            roads.push(batch);
        }
        let starts = Starts::for_stop(&graph, &edges).unwrap();
        let hit = starts.at(&graph, line.clone(), along, f64::INFINITY, &mut |x,y| {
            let d = (x - player.x).hypot(y - player.y);
            d > 25. && d < 330.
        }).unwrap().unwrap();
        let (lanes, edge, station, advance) = match line.stops[i].platform.as_deref() {
            Some("U1040Z12P") => (47, "25675273>25675240>0", 32.48394299245689, 0.),
            Some("U1040Z14P") => (93, "3896114959>1249876214>0", 61.1773428274725, 15.),
            _ => panic!("unexpected Anděl platform"),
        };
        assert_eq!(edges.len(), lanes);
        assert_eq!(hit.edge.raw().id, edge);
        assert!((hit.station - station).abs() < 1e-8);
        assert_eq!(hit.along, along + advance);
        cases += 1;
    }
    assert_eq!(cases, 2);
}

#[test]
#[ignore = "requires complete PID edition and actual Praha roads"]
fn hajova_real_trip_uses_graph_lane_and_matches_platform_across_clock_seek() {
    let source = PathBuf::from(std::env::var_os("SOP_TEST_PID").unwrap());
    let root = PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap());
    let index = Arc::new(MapIndex::decode(&fs::read(root.join("index.json")).unwrap()).unwrap());
    let mut graph = DriveGraph::default();
    let service = Prepared::prepare(
        index.clone(),
        &graph,
        &fs::read(source.join("buses.json")).unwrap(),
        &|| false,
    )
    .unwrap();
    let mut stops = Stops::prepare(&service.routes);
    let catalogue = service.routes.pilot.as_ref().unwrap();
    let trip = &catalogue.trips()[0];
    assert_eq!(trip.id, "227_111_260615");
    let halt = &trip.calls[1];
    let sign = stops
        .stops
        .iter()
        .position(|s| s.platform.as_deref() == Some(halt.platform.as_str()))
        .unwrap();
    // Board-only fixture. Supply the sign as placed, without certifying placement.
    stops.stops[sign].placed = true;
    let at = &stops.stops[sign];
    let mut pilot = Pilot::new(catalogue);
    let now = halt.arrival;
    pilot
        .begin(
            now,
            |_| panic!(),
            |x, y| (x - at.x).hypot(y - at.y) < 330.,
            Some(&halt.platform),
        )
        .unwrap();
    let offer = pilot.next_request().unwrap();
    assert_eq!(offer.schedule.key.trip, 0);
    let route = service.routes.lines.len();
    let line = &service.lines[route];
    let p = line.path.at(offer.along);
    let mut nearby = NearbyTiles::new(128).unwrap();
    Coverage::new(&index)
        .around([p.x, p.y], 190., &mut nearby)
        .unwrap();
    let mut roads = Vec::new();
    let mut edges = Vec::new();
    for &(_, tile) in nearby.entries() {
        let bytes = fs::read(root.join(format!("tiles/{}_{}.json", tile.0, tile.1))).unwrap();
        let data = Input::prepare_metadata(&index, tile, &bytes, &|| false).unwrap();
        let batch = graph.add_batch(data.drive).unwrap();
        edges.extend(batch.edges().iter().cloned());
        roads.push(batch);
    }
    let starts = Starts::for_stop(&graph, &edges).unwrap();
    let mut clearance = |x: f64, y: f64| (x - at.x).hypot(y - at.y) > 25.;
    let start = loop {
        let q = pilot.next_request().unwrap();
        assert_eq!(q.schedule.key, offer.schedule.key);
        if let Some(start) = starts
            .at(&graph, line.clone(), q.along, q.max, &mut clearance)
            .unwrap()
        {
            break start;
        }
        pilot.resolve(None).unwrap();
    };
    assert!(start.along < halt.along - 18.);
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
    traffic
        .prepare_controller(&graph, Default::default())
        .unwrap();
    traffic.prepare_buses(&graph).unwrap();
    let mut rng = sop_core::random::SessionRandom::default();
    let id = traffic.add_bus(&graph, start, &mut || rng.draw()).unwrap();
    let run = traffic.bus_agent(id).unwrap().bus().unwrap();
    assert_eq!(run.stop, 1);
    pilot.resolve(Some((id, run.along))).unwrap();
    assert_eq!(ids.available(), 1023);
    let mut board = board::Board::new();
    let mut timetable=departures::State::default();
    let raw=fs::read(source.join("buses.json")).unwrap();
    let shards:Vec<_>=service.routes.shards.iter().enumerate()
        .filter(|(_,needed)|**needed).map(|(i,_)|(i,fs::read(source.join(format!("bus-timetable-{i}.json"))).unwrap())).collect();
    let mut data=departures::Prepared::decode(&raw,shards.iter().map(|(i,bytes)|(*i,bytes.as_slice()))).unwrap();
    assert_eq!(data.stops.stops[sign].platform,at.platform);
    data.stops.stops[sign].placed=true;
    timetable.install(data);
    let clock=sop_core::clock::Clock{t:now,linked_time:false};
    // A tram temporarily takes over the HUD. The next life callback still
    // needs the upstream retry for the player's bus platform. Driving gates
    // the same sign immediately, even before the next 250 ms sample.
    for (eligible, point, retained) in [
        (true, [at.x, at.y], true),
        (false, [at.x, at.y], true),
        (true, [at.x + 12., at.y], true),
        (true, [at.x + 16., at.y], false),
    ] {
        board.update(0.25, point, eligible, &stops, &service.lines, &traffic,
            &|actor| (actor == id).then_some(route), now,
            &|actor| (actor == id).then_some((offer.schedule, trip))).unwrap();
        assert_eq!(board.selected, (eligible && retained).then_some(sign));
        assert!(board.sampled);
        timetable.for_sign(&clock,board.selected).unwrap();
        assert_eq!(timetable.platform.as_deref(),(eligible && retained).then_some(halt.platform.as_str()));
        assert_eq!(timetable.rows.iter().any(|r|r.trip==trip.id),eligible && retained);
        board.update(0.,point,!eligible,&stops,&service.lines,&traffic,
            &|_|panic!(),now,&|_|panic!()).unwrap();
        assert!(!board.sampled);
        assert_eq!(board.selected,(eligible && retained).then_some(sign));
        assert_eq!(board.pilot_platform(None, &service.lines), None);
        let platform = board.pilot_platform(Some(&stops), &service.lines);
        assert_eq!(platform, retained.then_some(halt.platform.as_str()));
        let mut probe = Pilot::<u32>::new(catalogue);
        probe.begin(now, |_| panic!(), |x, y| (x - at.x).hypot(y - at.y) < 330., platform).unwrap();
        let initial = probe.next_request().unwrap();
        assert_eq!(initial.schedule.key, offer.schedule.key);
        probe.resolve(None).unwrap();
        let retry = probe.next_request().filter(|q| q.schedule.key == initial.schedule.key);
        assert_eq!(retry.is_some(), retained);
        if let Some(q) = retry {
            assert!(q.along < initial.along);
        }
    }
    while pilot.next_request().is_some() {
        pilot.resolve(None).unwrap();
    }
    for follow in [true, false] {
        if !follow {
            pilot
                .begin(
                    now + 75.,
                    |_| sop_world::timetables::buses::pilot::Observed {
                        active: true,
                        along: run.along,
                        stop: run.stop,
                    },
                    |_, _| false,
                    None,
                )
                .unwrap();
        }
        let schedule = pilot.schedule_of(|candidate| candidate == id).unwrap();
        assert_eq!(schedule.follow_clock, follow);
        board
            .collect_due(
                sign,
                &stops,
                &service.lines,
                &traffic,
                &|actor| (actor == id).then_some(route),
                now + 75.,
                &|actor| (actor == id).then_some((schedule, trip)),
            )
            .unwrap();
        assert_eq!(board.due.len(), 1);
        let row = board.due[0];
        assert_eq!(row.id, id);
        assert!(row.mine && !row.here && row.eta > 0.);
        assert_eq!(row.scheduled, follow.then_some((0, halt.departure)));
        assert_eq!(
            row.late.map(f64::round),
            follow.then_some((row.eta + 75.).round())
        );
        eprintln!(
            "{} {} lanes={} along={} ETA={} late={:?}",
            trip.id,
            halt.name,
            edges.len(),
            run.along,
            row.eta,
            row.late
        );
    }
}
