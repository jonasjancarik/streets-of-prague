//! A graph, catalogue and timetable test. No world publication, placement,
//! contact or playable ride is certified by this test.
#[allow(dead_code)]
#[path = "../src/native_bus_board.rs"]
mod board;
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
    let stops = Stops::prepare(&service.routes);
    let catalogue = service.routes.pilot.as_ref().unwrap();
    let trip = &catalogue.trips()[0];
    assert_eq!(trip.id, "227_111_260615");
    let halt = &trip.calls[1];
    let sign = stops
        .stops
        .iter()
        .position(|s| s.platform.as_deref() == Some(halt.platform.as_str()))
        .unwrap();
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
    let starts = Starts::prepare(&graph, std::slice::from_ref(line), &edges).unwrap();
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
