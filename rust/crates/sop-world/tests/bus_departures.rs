use serde_json::{Value, json};
use sop_core::{
    clock::Clock,
    network::{DriveGraph, RawStreetEdge},
};
use sop_world::timetables::{
    DecodeError,
    buses::{self, Book, Ground, Placement, Routes, Stop, Stops},
};
#[path = "../../sop-native/src/native_departures.rs"]
mod native_departures;
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/bus-departures.json"
    ))
    .unwrap()
}
fn clock(t: f64) -> Clock {
    Clock {
        t,
        linked_time: false,
    }
}
fn book(f: &Value) -> Book {
    let mut b = Book::default();
    for s in f["shards"].as_array().unwrap() {
        b.insert(
            s["index"].as_u64().unwrap() as usize,
            s["raw"].as_str().unwrap().as_bytes(),
        )
        .unwrap();
    }
    b
}
fn compare(b: &Book, c: &Value) {
    let mut rows = [None; buses::MAX_REFS];
    let t = c["now"].as_f64().unwrap();
    let n = b
        .departures(c["platform"].as_str().unwrap(), &clock(t), &mut rows)
        .unwrap();
    let expected = c["rows"].as_array().unwrap();
    assert_eq!(n, expected.len());
    for (r, e) in rows[..n].iter().flatten().zip(expected) {
        assert_eq!(r.reference, e["ref"]);
        assert_eq!(r.headsign, e["headsign"]);
        assert_eq!(r.trip, e["trip"]);
        assert!((r.eta - e["eta"].as_f64().unwrap()).abs() < 1e-8);
        assert!((r.departure - e["departure"].as_f64().unwrap()).abs() < 1e-8);
        assert_eq!(format!("{:02}:{:02}", r.hour, r.minute), e["scheduled"]);
        assert_eq!(
            r.day
                .map(|d| ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d as usize]),
            e["scheduledDay"].as_str()
        );
    }
}
#[test]
fn actual_source_real_platform_schedules_and_service_day_rules() {
    let f = fixture();
    let b = book(&f);
    for c in f["cases"].as_array().unwrap() {
        compare(&b, c)
    }
    for c in f["focused"].as_array().unwrap() {
        let mut b = Book::default();
        b.insert(
            c["index"].as_u64().unwrap() as usize,
            c["raw"].as_str().unwrap().as_bytes(),
        )
        .unwrap();
        compare(&b, c);
    }
    for (s, n) in [("U361Z4P", 29), ("U361Z6P", 27)] {
        assert_eq!(buses::shard(s), n);
    }
}
struct TestGround(&'static str);
impl Ground for TestGround {
    fn loaded(&mut self, _: f64, _: f64) -> bool {
        self.0 != "unloaded"
    }
    fn on_road(&mut self, _: f64, _: f64) -> Option<bool> {
        if self.0 == "missing" {
            None
        } else {
            Some(self.0 == "road")
        }
    }
    fn solid(&mut self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn actual_source_pavement_placement_queries_real_graph_and_keeps_unready_positions() {
    let f = fixture();
    let raw: Vec<RawStreetEdge> = serde_json::from_value(f["drive"].clone()).unwrap();
    let mut graph = DriveGraph::default();
    let receipt = graph.add_batch(raw).unwrap();
    for c in f["placements"].as_array().unwrap() {
        let s = &c["stop"];
        let mut stop = Stop {
            x: s["x"].as_f64().unwrap(),
            y: s["y"].as_f64().unwrap(),
            angle: s["ang"].as_f64().unwrap(),
            name: s["name"].as_str().unwrap().into(),
            platform: None,
            placed: false,
            lines: Vec::new(),
        };
        let mode = c["mode"].as_str().unwrap();
        let mode = match mode {
            "road" => "road",
            "unloaded" => "unloaded",
            _ => "pavement",
        };
        // Tile receipts can legitimately repeat lane owners. The nearest
        // tie, submitted in Source order, must survive the old copy ceiling.
        let mut dense = Stop { x: stop.x, y: stop.y, angle: stop.angle,
            name: stop.name.clone(), platform: None, placed: false, lines: Vec::new() };
        let result = buses::place(&mut stop, receipt.edges(), &mut TestGround(mode)).unwrap();
        let repeated = receipt.edges().iter().cycle().take(4097.max(receipt.edges().len()));
        assert_eq!(buses::place_near(&mut dense, repeated, &mut TestGround(mode)).unwrap(), result);
        assert_eq!((dense.x, dense.y, dense.angle), (stop.x, stop.y, stop.angle));
        assert_eq!(result == Placement::Placed, c["placed"].as_bool().unwrap());
        for (a, e) in [stop.x, stop.y]
            .iter()
            .zip(c["position"].as_array().unwrap())
        {
            assert!(
                (a - e.as_f64().unwrap()).abs() < 1e-6,
                "{result:?}: {a} vs {e}"
            );
        }
    }
    // Missing candidate coverage is an explicit gate, never a successful sign.
    let mut stops =
        Stops::prepare(&Routes::decode(&serde_json::to_vec(&f["routes"]).unwrap()).unwrap());
    assert_eq!(
        buses::place(&mut stops.stops[0], &[], &mut TestGround("pavement")).unwrap(),
        Placement::MissingGraph
    );
    let before = (stops.stops[0].x, stops.stops[0].y);
    assert_eq!(
        buses::place(
            &mut stops.stops[0],
            receipt.edges(),
            &mut TestGround("missing")
        )
        .unwrap(),
        Placement::MissingRoad
    );
    assert_eq!((stops.stops[0].x, stops.stops[0].y), before);
    assert!(!stops.stops[0].placed);
}
#[test]
fn cached_native_rows_use_actual_clock_jumps_and_source_stop_hysteresis() {
    use native_departures::{Availability, Prepared, State};
    let f = fixture();
    let routes = serde_json::to_vec(&f["routes"]).unwrap();
    let shards: Vec<_> = f["shards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["index"].as_u64().unwrap() as usize,
                s["raw"].as_str().unwrap().as_bytes(),
            )
        })
        .collect();
    let mut p = Prepared::decode(&routes, shards).unwrap();
    assert_eq!(p.routes.lines.len(), 2);
    // Only this owner/cache test injects placement; source placement is tested
    // separately above. It is not proof of actual native map ground readiness.
    let id = p
        .stops
        .stops
        .iter()
        .position(|s| s.platform.as_deref() == Some("U361Z4P"))
        .unwrap();
    p.stops.stops[id].placed = true;
    let descriptor = p.routes.sign_descriptor(&p.stops.stops[id]).unwrap();
    assert_eq!(descriptor.name, "Malostranské náměstí");
    assert_eq!(descriptor.routes[0].reference, "194");
    assert_eq!(descriptor.routes[0].destination, "Florenc");
    assert!(descriptor.routes[0].preceding.is_empty());
    assert_eq!(
        descriptor.routes[0].following,
        [
            "Malostranská",
            "Staroměstská",
            "Mariánské náměstí",
            "Staroměstské náměstí",
            "Masná"
        ]
    );
    let (x, y) = (p.stops.stops[id].x, p.stops.stops[id].y);
    assert!(p.stops.at(x + 9., y, None).is_none());
    assert_eq!(p.stops.at(x + 14.9, y, Some(id)), Some(id));
    assert!(p.stops.at(x + 15., y, Some(id)).is_none());
    let mut state = State::default();
    state.install(p);
    assert_eq!(state.availability, Availability::Unplaced);
    state.update(0., &clock(43200.), x, y, true).unwrap();
    assert_eq!(state.availability, Availability::Ready);
    assert_eq!(state.name.as_deref(), Some("Malostranské náměstí"));
    let before = state.rows.clone();
    let revision = state.revision();
    assert!(state.lines()[0].contains("Malostranské"));
    assert!(
        !state
            .update(0., &clock(5. * 86400. + 120.), x, y, true)
            .unwrap()
    );
    assert_eq!(state.rows, before);
    assert_eq!(state.revision(), revision);
    state
        .update(0.25, &clock(5. * 86400. + 120.), x, y, true)
        .unwrap();
    assert_ne!(state.rows, before);
    assert!(state.revision() > revision);
    state.reset_scene();
    assert!(state.update(0., &clock(43200.), x, y, true).unwrap());
    assert_eq!(
        state.rows, before,
        "source fresh-page board must sample loaded clock immediately"
    );
    state.update(0.25, &clock(43200.), x, y, false).unwrap();
    assert!(state.lines().is_empty());
    assert_eq!(state.availability, Availability::Away);
    state.failed("actual worker failure".into());
    assert_eq!(state.availability, Availability::Failed);
    assert!(state.error.is_some());
    let empty = Prepared::decode(br#"{"lines":[],"timetables":[]}"#, []).unwrap();
    state.install(empty);
    assert_eq!(state.availability, Availability::Absent);
}
#[test]
fn bounded_failures_do_not_install_partial_schedules() {
    let mut b = Book::default();
    let n = buses::shard("P");
    assert!(
        b.insert(
            n,
            br#"{"P":{"1":{"weekday":[[0,"ok","t"],[null,"bad","u"]]}}}"#
        )
        .is_err()
    );
    assert!(!b.loaded(n));
    let raw = json!({"P":(0..257).map(|i|(i.to_string(),json!({"weekday":[]}))).collect::<serde_json::Map<_,_>>()});
    assert!(matches!(
        b.insert(n, &serde_json::to_vec(&raw).unwrap()),
        Err(DecodeError::Resource(_))
    ));
    assert!(!b.loaded(n));
    assert!(Routes::decode(&vec![b' '; 8 * 1024 * 1024 + 1]).is_err());
    assert!(
        b.departures("P", &clock(f64::NAN), &mut [None; buses::MAX_REFS])
            .is_err()
    );
}

#[test]
#[ignore = "requires explicitly supplied source-generated transit asset directory"]
fn actual_generated_asset_directory_is_complete_and_bounded() {
    let path = std::path::PathBuf::from(
        std::env::var_os("SOP_BUS_DEPARTURES_DATA").expect("explicit source asset directory"),
    );
    let raw = std::fs::read(path.join("buses.json")).unwrap();
    let routes = Routes::decode(&raw).unwrap();
    let mut shards = Vec::new();
    for (i, expected) in routes.shards.iter().enumerate() {
        if *expected {
            shards.push((
                i,
                std::fs::read(path.join(format!("bus-timetable-{i}.json"))).unwrap(),
            ));
        }
    }
    let p =
        native_departures::Prepared::decode(&raw, shards.iter().map(|(i, b)| (*i, b.as_slice())))
            .unwrap();
    assert_eq!(p.routes.lines.len(), 35);
    assert_eq!(p.book.stats().calls, 29776);
    assert_eq!(p.book.stats().loaded_shards, 44);
    for platform in ["U361Z4P", "U361Z6P"] {
        assert!(
            p.stops
                .stops
                .iter()
                .any(|s| s.platform.as_deref() == Some(platform))
        );
    }
    println!(
        "Actual source asset book {:?}, {} merged stops",
        p.book.stats(),
        p.stops.stops.len()
    );
}
