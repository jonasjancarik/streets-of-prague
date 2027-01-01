use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::network::*;
use std::{collections::HashMap, sync::Arc};

#[test]
fn the_divided_exit_waits_for_two_distinct_lanes_without_moving_the_stop_line() {
    let edge = |id: &str, u: &str, v: &str, points: [[f64; 2]; 2], oneway: bool| -> RawStreetEdge {
        serde_json::from_value(json!({
            "id":id, "u":u, "v":v, "pts":points, "hw":"residential", "oneway":oneway,
            "width":3.2, "lanes":1,
            "sourceLane":{"path":points,"middle":0.,"offset":0.,"speed":10.}
        })).unwrap()
    };
    let mut g = DriveGraph::default();
    let _roads = g.add_batch(vec![
        edge("approach", "a", "b", [[-30., -3.], [0., -3.]], false),
        edge("return", "b", "a", [[0., 3.], [-30., 3.]], false),
        edge("east", "b", "c", [[0., 0.], [60., -7.5]], true),
    ]).unwrap();
    let a = g.get("approach").unwrap().clone();
    let b = g.get("east").unwrap().clone();
    let bounds = || junction_stations(&a, &b, false, 0.);
    assert_eq!(bounds(), (23., 7.));
    let west = edge("west", "c", "b", [[60., 7.5], [0., 0.]], true);
    let loaded = g.add_batch(vec![west.clone()]).unwrap();
    let (end, split) = bounds();
    assert_eq!(end, 23.);
    assert!((13. ..=14.).contains(&split));
    assert_eq!(b.path().pts()[0], [0., 0.]);
    let from = g.get("west").unwrap().clone();
    let exit = g.get("return").unwrap().clone();
    let (end, next) = junction_stations(&from, &exit, false, 0.);
    assert_eq!(next, 7.);
    assert!((from.path().length() - end - split).abs() < 1e-8);
    // A driver whose route starts in the last few metres cannot
    // backtrack to an earlier stop line.
    let inside = from.path().length() - 3.;
    assert_eq!(junction_stations(&from, &exit, false, inside), (inside, 7.));
    drop(from);
    drop(g.release(loaded).unwrap());
    assert_eq!(bounds(), (23., 7.));
    let mut elevated = west;
    elevated.level = Some(1);
    let _other_deck = g.add_batch(vec![elevated]).unwrap();
    assert_eq!(bounds(), (23., 7.));
}

#[test]
fn overwide_one_way_fit_needs_a_full_lane_of_drift_before_using_the_mapped_road() {
    let edge: RawStreetEdge = serde_json::from_value(json!({
        "id":"a>b>0", "u":"a", "v":"b", "pts":[[0.,0.],[32.,0.]],
        "hw":"residential", "oneway":true, "lanes":1, "width":3.75, "kerb":[4.05,5.35],
        "sourceLane":{"path":[[0.,4.5],[32.,2.]],"middle":-3.3,"offset":-3.3,
            "width":6.9,"kerbs":[6.16,3.57],"speed":9.}
    })).unwrap();
    let retained = |e: RawStreetEdge| {
        let mut g = DriveGraph::default();
        let _batch = g.add_batch(vec![e]).unwrap();
        let road = g.get("a>b>0").unwrap();
        if road.raw().source_lane.is_none() {
            assert_eq!(road.path().pts(), &[[0., 0.], [32., 0.]]);
            assert_eq!(road.width(), 3.75);
        }
        road.raw().source_lane.is_some()
    };
    assert!(!retained(edge.clone()));
    let mut valid = edge.clone();
    valid.source_lane.as_mut().unwrap().width = Some(SurveyLane::width_limit(valid.width));
    assert!(retained(valid));
    let mut aligned = edge.clone();
    aligned.source_lane.as_mut().unwrap().path[0][1] = 3.5;
    assert!(retained(aligned));
    let mut short = edge.clone();
    short.pts[1][0] = 8.;
    assert!(retained(short));
    let mut limited = edge.clone();
    limited.source_lane.as_mut().unwrap().speed = 5.;
    assert!(retained(limited));
    let mut parked = edge;
    parked.park = Some([Some(ParkingOrientation::Parallel), None]);
    assert!(retained(parked));
}

#[test]
fn shoulder_of_a_parallel_ramp_does_not_move_the_lane_off_its_deck() {
    // Southbound branch of the flyover at Bertramka. The original
    // kerb estimate put the lane only 54.5 cm from the outer parapet.
    let mut e: RawStreetEdge = serde_json::from_value(json!({
        "id":"29901182>653434564>0","u":"29901182","v":"653434564",
        "hw":"trunk_link","oneway":true,"lanes":2,"width":7.5,"bridge":true,"level":1,
        "kerb":[5.08,7.7],"pts":[[-4819.76,1391.63],[-4821.29,1373.92],[-4823.08,1358.66]]
    })).unwrap();
    assert_eq!(kerb_middle(&e), 0.);
    assert_eq!(lane_offset(&e), 1.875);
    // Keep an inward shift for a narrower shoulder, and honour a
    // genuine need to make space on the left.
    e.kerb = Some([Some(3.25), Some(7.7)]);
    assert_eq!(kerb_middle(&e), -0.5);
    e.kerb = Some([Some(5.), Some(2.5)]);
    assert_eq!(kerb_middle(&e), 1.25);
    // On Ústecká only 15 cm of the apparent 2.31 m surplus is
    // needed to fit the left lane.
    e.width = 7.;
    e.kerb = Some([Some(5.81), Some(3.35)]);
    assert!((lane_offset(&e) - 1.90).abs() < 1e-6);
    e.width = 7.5;
    e.kerb = Some([Some(5.), Some(7.7)]);
    e.bridge = false;
    assert_eq!(kerb_middle(&e), 1.25);
}

#[test]
fn lazarska_kerbs_do_not_follow_the_mouth_of_the_side_street() {
    // At Magdalény Rettigové the fitted westbound lane ran through
    // the living street sign. The measured street is narrower than
    // the mapped eight metres, even though the fit gets wider.
    let west: RawStreetEdge = serde_json::from_value(json!({
        "id":"25656665>27024738>0", "u":"25656665", "v":"27024738",
        "hw":"residential", "width":8, "kerb":[3.51,3.72],
        "pts":[[-3236.70,2170.15],[-3250.58,2170.78]],
        "sourceLane":{
            "path":[[-3236.254,2172.282],[-3249.891,2175.762]],
            "center":[[-3236.707,2170.005],[-3250.491,2172.746]],
            "kerbs":[6.007,6.007],"rel":[2.322,3.075],
            "middle":0.91137,"offset":3.23369,"width":9.289,"speed":9
        }
    }))
    .unwrap();
    let mut east = west.clone();
    std::mem::swap(&mut east.u, &mut east.v);
    east.id = "27024738>25656665>0".into();
    east.pts.reverse();
    east.kerb = Some([Some(3.44), Some(3.52)]);
    let rev = east.source_lane.as_mut().unwrap();
    rev.path = vec![[-3250.944, 2170.469], [-3237.160, 2167.727]];
    rev.center.as_mut().unwrap().reverse();
    rev.rel = None;
    rev.middle = -0.91137;
    rev.offset = 1.41095;
    for pair in [[west.clone(), east.clone()], [east, west.clone()]] {
        let mut graph = DriveGraph::default();
        let _batch = graph.add_batch(Vec::from(pair)).unwrap();
        let edges = graph.edges();
        for edge in edges {
            let path = edge.path();
            let gap = project(path, -3246.62476, 2175.06016, 0., path.length()).d;
            assert!(gap > 2., "gap to post {gap}");
        }
        assert_eq!(edges[0].middle(), -edges[1].middle());
        assert!(edges[0].lane_offset() + edges[1].lane_offset() > 3.5);
    }
    let preserve = |change: fn(&mut RawStreetEdge)| {
        let mut e = west.clone();
        change(&mut e);
        let mut graph = DriveGraph::default();
        let _batch = graph.add_batch(vec![e.clone()]).unwrap();
        assert_eq!(graph.edges()[0].path().pts(), e.source_lane.unwrap().path);
    };
    preserve(|e| e.kerb = Some([Some(5.), Some(4.)]));
    preserve(|e| e.kerb = Some([Some(1.5), Some(3.5)]));
    preserve(|e| e.source_lane.as_mut().unwrap().center = Some(e.pts.clone()));
    preserve(|e| e.source_lane.as_mut().unwrap().center.as_mut().unwrap()[0][1] += 2.);
    preserve(|e| e.source_lane.as_mut().unwrap().speed = 6.);
    preserve(|e| e.lanes = Some(3.));
    preserve(|e| e.bridge = true);
    preserve(|e| e.oneway = true);
    preserve(|e| e.pts[0][0] += 10.);
}

#[test]
fn olsanske_namesti_two_way_bus_path_avoids_the_crossing_island() {
    let street: RawStreetEdge = serde_json::from_value(json!({
        "id":"29527227>29403188>0", "u":"29527227", "v":"29403188", "hw":"tertiary",
        "width":13.5, "lanes":4, "park":["no","no"], "kerb":[11.4,6.75],
        "pts":[[-465.57,2549.61],[-469.17,2555.72],[-471.01,2558.83],[-474.51,2564.71]],
        "sourceLane":{
            "path":[[-456.98,2554.67],[-458.78,2557.72],[-460.59,2560.79],
                [-462.44,2563.92],[-464.20,2566.87],[-465.95,2569.81]],
            "middle":4.90203,"offset":9.96453,"width":13.5,"speed":12
        }
    })).unwrap();
    let mut return_way = street.clone();
    std::mem::swap(&mut return_way.u, &mut return_way.v);
    return_way.id = "29403188>29527227>0".into();
    return_way.pts.reverse();
    return_way.kerb = Some([Some(6.75), Some(11.53)]);
    let reverse = return_way.source_lane.as_mut().unwrap();
    reverse.middle *= -1.;
    reverse.offset = 0.16047;
    reverse.path = offset_line(&return_way.pts, reverse.offset);

    let mut g = DriveGraph::default();
    let exit: RawStreetEdge = serde_json::from_value(json!({
        "id":"29403188>1483392071>0", "u":"29403188", "v":"1483392071", "hw":"tertiary",
        "width":10.25,"lanes":3,"pts":[[-474.51,2564.71],[-488.53,2588.59]],
        "sourceLane":{
            "path":[[-468.50,2568.34],[-470.19,2571.10],[-472.01,2573.90],[-475.46,2579.00],
                [-477.93,2582.25],[-480.27,2585.33],[-482.53,2588.29],[-484.61,2591.34]],
            "middle":0.05,"offset":6.13,"speed":12
        }
    })).unwrap();
    let _batch = g.add_batch(vec![street.clone(), return_way, exit]).unwrap();
    let bus = &g.edges()[0];
    let other = &g.edges()[1];
    assert_eq!(bus.middle(), -other.middle());
    assert!((bus.lane_offset() + other.lane_offset() - 10.125).abs() < 1e-6);
    assert_eq!(bus.middle(), 0.);
    // The bus leaves the lane before its raw endpoint. Check the
    // driven connector through to the next surveyed lane, including
    // the third person encountered at the near end of the island.
    let path = bus.path();
    let next = &g.edges()[2];
    let (end, start) = junction_stations(bus, next, true, 0.);
    let (a, b) = (path.at(end), next.path().at(start));
    let curve = junction_curve(a, b).unwrap();
    for (s, target) in [(0., a), (curve.length(), b)] {
        let q = curve.at(s);
        assert!((q.x - target.x).hypot(q.y - target.y) < 1e-6);
        assert!((q.ang - target.ang).abs() < 0.2);
    }
    for [x, y] in [[-466.66, 2570.95], [-467.21, 2571.49], [-467.3573, 2570.6837]] {
        assert!(project(path, x, y, 0., path.length()).d > 2.5);
        assert!(project(&curve, x, y, 0., curve.length()).d > 2.5);
    }

    let preserved = |change: fn(&mut RawStreetEdge)| {
        let mut edge = street.clone();
        change(&mut edge);
        let mut graph = DriveGraph::default();
        let _batch = graph.add_batch(vec![edge.clone()]).unwrap();
        assert_eq!(graph.edges()[0].path().pts(), edge.source_lane.unwrap().path);
    };
    preserved(|e| e.oneway = true);
    preserved(|e| e.bridge = true);
    preserved(|e| e.kerb = None);
    preserved(|e| e.pts[0][1] -= 40.);
    preserved(|e| e.source_lane.as_mut().unwrap().width = Some(12.));
    preserved(|e| e.source_lane.as_mut().unwrap().kerbs = Some([6.75, 6.75]));
    preserved(|e| e.source_lane.as_mut().unwrap().speed = 8.);
    preserved(|e| e.source_lane.as_mut().unwrap().middle = 1.5);
    preserved(|e| e.park = Some([Some(ParkingOrientation::Parallel), None]));
}

#[test]
fn ordinary_traffic_leaves_a_reserved_tram_corridor_to_buses() {
    let mut g = DriveGraph::default();
    let roads = |v| serde_json::from_value(v).unwrap();
    let _start = g.add_batch(roads(json!([
        {"id":"a","u":"p","v":"q","pts":[[0,0],[60,0]],"hw":"primary","oneway":true,"width":9},
        {"id":"b","u":"q","v":"r","pts":[[60,0],[120,0]],"hw":"busway","oneway":true,"width":6}
    ]))).unwrap();
    let start = g.edges()[0].clone();
    assert!(g.next_edge(&start, 0., false, true).unwrap().is_none());
    for (main, lean) in [(true, true), (true, false), (false, false)] {
        assert_eq!(g.next_edge(&start, 0., main, lean).unwrap().unwrap().raw().id, "b");
    }
    let _parallel = g.add_batch(roads(json!([
        {"id":"c","u":"q","v":"s","pts":[[60,0],[120,5]],"hw":"primary","oneway":true,"width":9}
    ]))).unwrap();
    for draw in [0., 0.5, 0.999] {
        assert_eq!(g.next_edge(&start, draw, false, true).unwrap().unwrap().raw().id, "c");
    }
}

#[test]
fn ceskobrodska_to_ucnovska_can_borrow_space_from_both_approaches() {
    // At Spojovací the last chord of the short diagonal road goes
    // 0.73 m past the outgoing tangent. Advancing just the exit by
    // the usual clearance would turn the first chord backwards.
    let lane = Polyline::new(vec![
        [2344.66510, 3581.05522], [2340.85277, 3584.54890], [2335.92769, 3589.19492],
    ]).unwrap();
    let exit = Polyline::new(vec![
        [2333.95422, 3585.96923], [2337.75482, 3587.47383], [2341.55542, 3588.97843],
        [2345.35602, 3590.48303], [2349.15673, 3591.98768],
    ]).unwrap();
    let trim = lane.length() / 3.;
    let rev = |p: &Polyline| Polyline::new(p.pts().iter().rev().copied().collect()).unwrap();
    for (a, b) in [(lane.clone(), exit.clone()), (rev(&exit), rev(&lane))] {
        let (end, start) = junction_extent(&a, &b, trim, 0.);
        assert!(end < a.length() - trim && start > trim);
        assert!(end >= a.length() / 3. + 0.25 && start <= b.length() * (2. / 3.) - 0.25);
        let (p, q) = (a.at(end), b.at(start));
        let progress = |h: f64| (q.x - p.x) * h.cos() + (q.y - p.y) * h.sin();
        assert!(progress(p.ang) > 2.8 && progress(q.ang) > 2.8);
        let arc = junction_curve(p, q).unwrap();
        let direction = |i: usize| {
            let (s, t) = (arc.pts()[i], arc.pts()[i + 1]);
            (t[1] - s[1]).atan2(t[0] - s[0])
        };
        assert!(turn_of(p.ang, direction(0)).abs() < 0.2);
        assert!(turn_of(direction(arc.pts().len() - 2), q.ang).abs() < 0.2);
    }
}

#[test]
fn keep_offset_approaches_forward_when_both_lane_ends_overrun_the_turn() {
    // At right angles, both trimmed lanes extend a metre beyond
    // the intersection. Give the preceding connector its space too.
    let lane = Polyline::new(vec![[-12., 0.], [5., 0.]]).unwrap();
    for side in [-1., 1.] {
        let exit = Polyline::new(vec![[0., -5. * side], [0., 12. * side]]).unwrap();
        let (end, start) = junction_extent(&lane, &exit, 4., 0.);
        let (a, b) = (lane.at(end), exit.at(start));
        assert!((a.x + 3.).abs() < 1e-8 && (b.y - 3. * side).abs() < 1e-8);
        for w in junction_curve(a, b).unwrap().pts().windows(2) {
            assert!(w[1][0] > w[0][0] && (w[1][1] - w[0][1]) * side > 0.);
        }
        assert_eq!(junction_extent(&lane, &exit, 4., 12.5), (13., 4.));
    }
}

#[test]
fn an_offset_turn_borrows_space_only_on_the_reversing_end() {
    // The short approach runs four metres past the other lane,
    // as at the turns at both ends of most Legií.
    let lane = Polyline::new(vec![[0., -5.], [0., 4.]]).unwrap();
    let exit = Polyline::new(vec![[0., 0.], [10., 0.]]).unwrap();
    let rev = |p: &Polyline| Polyline::new(p.pts().iter().rev().copied().collect()).unwrap();
    for (a, b) in [(lane.clone(), exit.clone()), (rev(&exit), rev(&lane))] {
        let (end, start) = junction_extent(&a, &b, 3., 0.);
        assert!((end == a.length() - 3.) ^ (start == 3.));
        assert!(end >= a.length() / 3. + 0.25);
        assert!(start <= b.length() * (2. / 3.) - 0.25);
        let (from, to) = (a.at(end), b.at(start));
        let turn = junction_curve(from, to).unwrap();
        for w in turn.pts().windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            assert!(dx * from.ang.cos() + dy * from.ang.sin() > 0.);
            assert!(dx * to.ang.cos() + dy * to.ang.sin() > 0.);
        }
    }
    // Never cut back across the preceding junction. Do not invent a
    // new link if two adjacent curves already consume all the space.
    assert_eq!(junction_extent(&lane, &exit, 3., 5.9), (6., 3.));
}

#[test]
fn the_motol_ramp_does_not_double_back_at_either_end() {
    // At a shallow junction the tangent intersection lies six metres
    // beyond the exit. Check forward progress in both directions.
    let a = PathPoint { x: -9325.533, y: 953.579, ang: -1.449 };
    let b = PathPoint { x: -9320.875, y: 932.147, ang: -1.793 };
    let back = |p: PathPoint| PathPoint { ang: p.ang + std::f64::consts::PI, ..p };
    let rev = junction_curve(back(b), back(a)).unwrap();
    let fwd = junction_curve(a, b).unwrap();
    for (p, q) in fwd.pts().iter().zip(rev.pts().iter().rev()) {
        assert!((p[0] - q[0]).hypot(p[1] - q[1]) < 1e-8);
    }
    for (from, to) in [(a, b), (back(b), back(a))] {
        let path = junction_curve(from, to).unwrap();
        assert_eq!(path.pts()[0], [from.x, from.y]);
        assert_eq!(path.pts()[8], [to.x, to.y]);
        for w in path.pts().windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            for h in [from.ang, to.ang] {
                assert!(dx * h.cos() + dy * h.sin() > 0., "backwards segment {w:?}");
            }
        }
    }
}

#[test]
fn sharp_connectors_mirror_and_do_not_displace_a_wider_bus_exit() {
    let a = PathPoint { x: 0., y: 0., ang: 0. };
    let bend = |side: f64, angle: f64| {
        junction_curve(a, PathPoint { x: 1., y: side * 3., ang: -side * angle }).unwrap()
    };
    assert_eq!(bend(1., 2.39).pts().len(), 9);
    let left = bend(1., 2.401);
    let right = bend(-1., 2.401);
    assert_eq!(left.pts().len(), 29);
    for (p, q) in left.pts().iter().zip(right.pts()) {
        assert_eq!(*p, [q[0], -q[1]]);
    }

    let mut g = DriveGraph::default();
    let roads = |v| serde_json::from_value(v).unwrap();
    let _main = g.add_batch(roads(json!([
        {"id":"a","u":"p","v":"q","pts":[[0,0],[60,0]],"hw":"primary","oneway":true,"width":9},
        {"id":"b","u":"q","v":"r","pts":[[60,0],[0,3]],"hw":"primary","oneway":true,"width":9}
    ]))).unwrap();
    let start = g.edges()[0].clone();
    assert_eq!(g.next_edge(&start, 0., true, false).unwrap().unwrap().raw().id, "b");
    let _other = g.add_batch(roads(json!([
        {"id":"c","u":"q","v":"s","pts":[[60,0],[60,60]],"hw":"residential","oneway":true,"width":9}
    ]))).unwrap();
    for main in [false, true] {
        for lean in [false, true] {
            assert_eq!(g.next_edge(&start, 0., main, lean).unwrap().unwrap().raw().id, "c");
        }
    }
}

#[test]
fn worker_memory_reservation_competes_with_graphs_and_releases_after_handoff() {
    let budget = GraphBudget::new(GraphLimits {
        bytes: 1024 * 1024,
        ..Default::default()
    });
    let memory = budget.reserve_memory(budget.limits().bytes).unwrap();
    let mut graph = DriveGraph::with_budget(budget.clone());
    assert!(graph.add_batch(vec![raw("worker-contention")]).is_err());
    let used = budget.usage();
    assert_eq!((used.edges, used.points, used.references), (0, 0, 0));
    assert_eq!(used.bytes, budget.limits().bytes);
    std::thread::spawn(move || drop(memory)).join().unwrap();
    assert_eq!(budget.usage().bytes, 0);
    let batch = graph.add_batch(vec![raw("after-worker")]).unwrap();
    drop(graph.release(batch).unwrap());
    let used = budget.usage();
    assert_eq!((used.edges, used.points, used.bytes, used.references), (0, 0, 0, 0));
}
#[derive(Deserialize)]
struct Fixture {
    scenarios: Vec<Scenario>,
    polylines: Vec<Value>,
    curves: Vec<Value>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct Event {
    add: Option<String>,
    remove: Option<String>,
    #[serde(default)]
    drive: Vec<RawStreetEdge>,
    #[serde(default)]
    walk: Vec<RawStreetEdge>,
    expected: Value,
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9,
            "{path}: {a}!={b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path} fields");
            for (k, a) in a {
                compare(a, &b[k], &format!("{path}.{k}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path} count");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn drive(e: &DriveEdge) -> Value {
    json!({"raw":e.raw(),"n":e.serial(),"refs":e.refs(),"twin":e.twin(),"lane_offset":e.lane_offset(),"lane_levels":e.lane_levels(),"speed":e.speed(),"path":e.path(),"hint":([-1.,0.,5.,10.,20.,1e4].map(|s|json!({"s":s,"level":level_on_lane(e,s),"hint":road_hint(e,s)})))})
}
fn walk(e: &WalkEdge) -> Value {
    json!({"raw":e.raw(),"n":e.serial(),"refs":e.refs(),"side":e.side(),"path":e.path()})
}
#[test]
fn actual_source_graph_streams_preserve_seams_refs_twins_queries_and_path_choices() {
    let fixture: Fixture =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/network.json")).unwrap();
    for scenario in fixture.scenarios {
        let mut dg = DriveGraph::default();
        let mut wg = WalkGraph::default();
        let mut db = HashMap::new();
        let mut wb = HashMap::new();
        let mut retired_d = vec![];
        let mut retired_w = vec![];
        for (i, event) in scenario.events.into_iter().enumerate() {
            let label = format!("{} event{i}", scenario.name);
            let (gone_d, gone_w, fresh) = if let Some(key) = event.add {
                let d = dg.add_batch(event.drive).unwrap();
                let w = wg.add_batch(event.walk).unwrap();
                let fresh = w.fresh().iter().map(|e| e.serial()).collect::<Vec<_>>();
                db.insert(key.clone(), d);
                wb.insert(key, w);
                (vec![], vec![], fresh)
            } else {
                let key = event.remove.unwrap();
                let d = dg.release(db.remove(&key).unwrap()).unwrap();
                let w = wg.release(wb.remove(&key).unwrap()).unwrap();
                let ds = d.iter().map(|e| e.serial()).collect();
                let ws = w.iter().map(|e| e.serial()).collect();
                retired_d.extend(d);
                retired_w.extend(w);
                (ds, ws, vec![])
            };
            let ex = &event.expected;
            compare(
                &json!(dg.edges().iter().map(|e| drive(e)).collect::<Vec<_>>()),
                &ex["drive"],
                &label,
            );
            compare(
                &json!(wg.edges().iter().map(|e| walk(e)).collect::<Vec<_>>()),
                &ex["walk"],
                &label,
            );
            compare(
                &json!(retired_d.iter().map(|e| drive(e)).collect::<Vec<_>>()),
                &ex["retired_drive"],
                &label,
            );
            compare(
                &json!(retired_w.iter().map(|e| walk(e)).collect::<Vec<_>>()),
                &ex["retired_walk"],
                &label,
            );
            assert_eq!(json!(dg.count()), ex["drive_count"]);
            assert_eq!(json!(wg.count()), ex["walk_count"]);
            assert_eq!(json!(gone_d), ex["gone_drive"]);
            assert_eq!(json!(gone_w), ex["gone_walk"]);
            assert_eq!(json!(fresh), ex["fresh"]);
            for out in ex["drive_out"].as_array().unwrap() {
                let node = out[0].as_str().unwrap();
                assert_eq!(
                    json!(
                        dg.outgoing(node)
                            .iter()
                            .map(|e| e.serial())
                            .collect::<Vec<_>>()
                    ),
                    out[1]
                );
            }
            for adj in ex["walk_adj"].as_array().unwrap() {
                let node = adj[0].as_str().unwrap();
                assert_eq!(
                    json!(
                        wg.adjacent(node)
                            .iter()
                            .map(|(e, f)| json!([e.serial(), f]))
                            .collect::<Vec<_>>()
                    ),
                    adj[1]
                );
            }
            for choice in ex["choices"].as_array().unwrap() {
                let n = choice["edge"].as_u64().unwrap();
                let e = dg
                    .edges()
                    .iter()
                    .chain(&retired_d)
                    .find(|e| e.serial().0 == n)
                    .unwrap();
                let next = dg
                    .next_edge(
                        e,
                        choice["random"].as_f64().unwrap(),
                        choice["main"].as_bool().unwrap(),
                        choice["lean"].as_bool().unwrap(),
                    )
                    .unwrap();
                assert_eq!(
                    json!(next.map(|e| e.serial())),
                    choice["next"],
                    "{label} next {choice}"
                );
            }
            for q in ex["starts"].as_array().unwrap() {
                let point = [
                    q["point"][0].as_f64().unwrap(),
                    q["point"][1].as_f64().unwrap(),
                ];
                let hit = dg
                    .start_on(dg.edges(), point, q["h"].as_f64().unwrap())
                    .unwrap();
                assert_eq!(
                    json!(hit.as_ref().map(|(e, _)| e.serial())),
                    q["edge"],
                    "{label} start {q}"
                );
                compare(&json!(hit.map(|(_, p)| p.s)), &q["s"], &label);
            }
            for q in ex["walks"].as_array().unwrap() {
                let point = [
                    q["point"][0].as_f64().unwrap(),
                    q["point"][1].as_f64().unwrap(),
                ];
                let level = q["level"].as_i64().map(|n| n as i32);
                let blocked = q["blocked"].as_bool().unwrap();
                let mut candidates = wg.edges().to_vec();
                candidates.extend(wg.edges().iter().take(3).cloned());
                let hit = wg
                    .nearest(&candidates, point, level, 30., |_, b, _| {
                        !blocked || b[0] < 13.
                    })
                    .unwrap();
                assert_eq!(
                    json!(hit.as_ref().map(|(e, _)| e.serial())),
                    q["edge"],
                    "{label} walk {q}"
                );
                compare(&json!(hit.as_ref().map(|(_, p)| p.s)), &q["s"], &label);
                compare(&json!(hit.map(|(_, p)| p.d)), &q["d"], &label);
            }
        }
    }
}
#[test]
fn actual_polyline_projection_slice_and_junction_helpers() {
    let f: Fixture =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/network.json")).unwrap();
    for c in f.polylines {
        let pts = serde_json::from_value(c["pts"].clone()).unwrap();
        let p = Polyline::new(pts).unwrap();
        compare(&json!(&p), &c["path"], "path");
        for q in c["at"].as_array().unwrap() {
            compare(&json!(p.at(q["s"].as_f64().unwrap())), &q["p"], "at");
        }
        for q in c["projects"].as_array().unwrap() {
            compare(
                &json!(project(
                    &p,
                    q["x"].as_f64().unwrap(),
                    q["y"].as_f64().unwrap(),
                    q["s0"].as_f64().unwrap(),
                    q["s1"].as_f64().unwrap()
                )),
                &q["result"],
                "project",
            );
        }
        for q in c["slices"].as_array().unwrap() {
            compare(
                &json!(slice_path(
                    &p,
                    q["s0"].as_f64().unwrap(),
                    q["s1"].as_f64().unwrap()
                )),
                &q["result"],
                "slice",
            );
        }
    }
    for c in f.curves {
        let a = serde_json::from_value(c["a"].clone()).unwrap();
        let b = serde_json::from_value(c["b"].clone()).unwrap();
        compare(&json!(junction_curve(a, b).unwrap()), &c["result"], "curve");
    }
}
fn raw(id: &str) -> RawStreetEdge {
    serde_json::from_value(
        json!({"id":id,"u":"a","v":"b","hw":"residential","width":6.,"pts":[[0.,0.],[10.,0.]]}),
    )
    .unwrap()
}
#[test]
fn retained_geometry_is_charged_shared_budget_and_foreign_receipt_is_returned() {
    let limits = GraphLimits {
        edges: 1,
        points: 4,
        ..Default::default()
    };
    let budget = GraphBudget::new(limits);
    let mut a = DriveGraph::with_budget(budget.clone());
    let mut b = DriveGraph::with_budget(budget.clone());
    let mut w = WalkGraph::with_budget(budget.clone());
    let receipt = a.add_batch(vec![raw("one")]).unwrap();
    let held = receipt.edges()[0].clone();
    let before = budget.usage();
    assert_eq!(before.edges, 1);
    assert_eq!(before.points, 4);
    let foreign = b.release(receipt).unwrap_err().batch;
    assert_eq!(a.get("one").unwrap().refs(), 1);
    assert_eq!(budget.usage().references, 1);
    let gone = a.release(foreign).unwrap();
    drop(gone);
    assert_eq!(budget.usage().edges, 1);
    assert_eq!(held.refs(), 0);
    assert_eq!(held.path().at(5.).x, 5.);
    assert!(w.add_batch(vec![raw("walk")]).is_err());
    assert!(b.add_batch(vec![raw("two")]).is_err());
    assert_eq!(b.count(), 0);
    assert!(b.edges().is_empty());
    drop(held);
    assert_eq!(budget.usage().edges, 0);
    assert_eq!(budget.usage().points, 0);
    assert_eq!(budget.usage().bytes, 0);
    assert_eq!(budget.usage().references, 0);
    let receipt = w.add_batch(vec![raw("walk")]).unwrap();
    drop(w.release(receipt).unwrap());
    assert_eq!(budget.usage().edges, 0);
}
#[test]
fn admission_failure_is_atomic_counters_bounded_and_readded_ids_get_new_identity() {
    let mut g = DriveGraph::default();
    let first = g.add_batch(vec![raw("edge")]).unwrap();
    let held = first.edges()[0].clone();
    let usage = g.budget().usage();
    let mut bad = raw("bad");
    bad.pts.truncate(1);
    assert!(g.add_batch(vec![raw("edge"), raw("new"), bad]).is_err());
    assert_eq!(g.count(), 1);
    assert_eq!(held.refs(), 1);
    assert_eq!(g.budget().usage().edges, usage.edges);
    assert_eq!(g.budget().usage().references, usage.references);
    drop(g.release(first).unwrap());
    let second = g.add_batch(vec![raw("edge")]).unwrap();
    assert_ne!(held.serial(), second.edges()[0].serial());
    assert!(!Arc::ptr_eq(&held, &second.edges()[0]));
    let limits = GraphLimits {
        bytes: 1,
        ..Default::default()
    };
    let mut tight = DriveGraph::with_budget(GraphBudget::new(limits));
    assert!(tight.add_batch(vec![raw("x")]).is_err());
    assert_eq!(tight.budget().usage().edges, 0);
    assert_eq!(tight.budget().usage().references, 0);
    let mut bad = raw("nan");
    bad.kerb = Some([Some(f64::NAN), None]);
    assert!(g.add_batch(vec![bad]).is_err());
    let no_reverse = g.get("edge").unwrap().clone();
    assert!(g.outgoing("b").is_empty());
    assert!(
        g.next_edge(&no_reverse, 0.5, false, false)
            .unwrap()
            .is_none()
    );
    let other = DriveGraph::default();
    assert!(other.next_edge(&no_reverse, 0.5, false, false).is_err());
    assert!(g.next_edge(&no_reverse, 1., false, false).is_err());
    drop(g.release(second).unwrap());
}
#[test]
fn preparation_and_query_caps_reject_before_graph_mutation() {
    for limits in [
        GraphLimits {
            batch_edges: 0,
            ..Default::default()
        },
        GraphLimits {
            edge_points: 1,
            ..Default::default()
        },
        GraphLimits {
            text_bytes: 0,
            ..Default::default()
        },
        GraphLimits {
            points: 3,
            ..Default::default()
        },
        GraphLimits {
            references: 0,
            ..Default::default()
        },
    ] {
        let mut graph = DriveGraph::with_budget(GraphBudget::new(limits));
        assert!(graph.add_batch(vec![raw("bounded")]).is_err());
        assert_eq!(graph.count(), 0);
        assert!(graph.edges().is_empty());
        let u = graph.budget().usage();
        assert_eq!((u.edges, u.points, u.bytes, u.references), (0, 0, 0, 0));
    }
    let budget = GraphBudget::new(GraphLimits {
        candidates: 0,
        ..Default::default()
    });
    let mut d = DriveGraph::with_budget(budget.clone());
    let mut w = WalkGraph::with_budget(budget);
    let mut back = raw("back");
    back.u = "b".into();
    back.v = "a".into();
    let b = d.add_batch(vec![raw("a"), back]).unwrap();
    assert!(d.start_on(d.edges(), [0., 0.], 0.).is_err());
    assert!(d.next_edge(&b.edges()[1], 0.5, false, false).is_err());
    let b = w.add_batch(vec![raw("walk")]).unwrap();
    assert!(
        w.nearest(b.edges(), [0., 0.], None, 30., |_, _, _| true)
            .is_err()
    );
    drop(w.release(b).unwrap());
    let mut other = WalkGraph::default();
    let foreign = other.add_batch(vec![raw("foreign")]).unwrap();
    let mut wrong = WalkGraph::default();
    let returned = wrong.release(foreign).unwrap_err().batch;
    drop(other.release(returned).unwrap());
    let mut bad = raw("huge");
    bad.pts[1] = [f64::MAX, f64::MAX];
    let mut graph = DriveGraph::default();
    assert!(graph.add_batch(vec![bad]).is_err());
    assert_eq!(graph.count(), 0);
}
