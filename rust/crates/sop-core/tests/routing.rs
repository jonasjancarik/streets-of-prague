use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{network::*, routing::*};
use std::{cell::Cell, sync::Arc};

#[test]
fn opletalova_does_not_send_an_ordinary_driver_around_the_tram_stop_to_turn_back() {
    // Mapped lane paths at Senovazne namesti. The first and last
    // tangents differ by 2.38 rad, the connector tangents by 2.54.
    let road = |a: u8, b: u8, name: &str, pts: &[[f64; 2]]| {
        serde_json::from_value::<RawStreetEdge>(json!({
            "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(), "name":name,
            "hw":"secondary", "oneway":true, "lanes":1, "width":3.75, "pts":pts
        })).unwrap()
    };
    let approach = road(0, 1, "Opletalova", &[
        [-2212.856,2940.985], [-2211.916,2948.306], [-2211.705,2950.002],
    ]);
    let back = road(1, 2, "Opletalova", &[
        [-2210.369,2946.686], [-2211.941,2945.389], [-2214.416,2942.641],
        [-2217.4,2939.925], [-2220.424,2937.186],
    ]);
    let onward = road(1, 3, "Senovazne namesti", &[
        [-2212.818,2956.112], [-2217.037,2956.249], [-2225.2,2956.5],
    ]);
    let mut g = DriveGraph::default();
    let _roads = g.add_batch(vec![approach, back]).unwrap();
    let pick = |g: &DriveGraph, lean| {
        g.next_edge(&g.edges()[0], 0., false, lean).unwrap().unwrap().raw().id.clone()
    };
    assert_eq!(pick(&g, true), "1>2");
    let _exit = g.add_batch(vec![onward]).unwrap();
    assert_eq!(pick(&g, false), "1>2");
    assert_eq!(pick(&g, true), "1>3");
}

#[test]
fn shared_dead_end_uses_the_current_exits_and_keeps_a_sole_continuation() {
    struct Tracks { parallel: bool }
    impl sop_core::play::Ground for Tracks {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn crossing_rail(&self, x: f64, _: f64, level: i32, along: [f64; 2]) -> bool {
            level == 0 && x > 34. && (self.parallel == (along[1].abs() > 0.9))
        }
    }

    let node = [[0., 0.], [20., 0.], [40., 0.], [20., -20.], [60., 0.]];
    let road = |a: usize, b: usize| {
        serde_json::from_value::<RawStreetEdge>(json!({
            "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(),
            "hw":"residential", "lanes":2, "width":7., "pts":[node[a],node[b]]
        })).unwrap()
    };
    let mut g = DriveGraph::default();
    let streets = g.add_batch(vec![road(0, 1), road(1, 2), road(2, 1)]).unwrap();
    let approach = &streets.edges()[0];
    let choice = |g: &DriveGraph| g.next_edge(approach, 0., false, true).unwrap().unwrap().raw().id.clone();
    let exit = g.add_batch(vec![road(1, 3)]).unwrap();
    streets.record_shared_lanes(&Tracks { parallel: false });
    assert_eq!(choice(&g), "1>2");
    streets.record_shared_lanes(&Tracks { parallel: true });
    assert_eq!(choice(&g), "1>3");
    let onward = g.add_batch(vec![road(2, 4)]).unwrap();
    assert_eq!(choice(&g), "1>2");
    drop(g.release(onward).unwrap());
    assert_eq!(choice(&g), "1>3");
    drop(g.release(exit).unwrap());
    assert_eq!(choice(&g), "1>2");
}

#[test]
fn shared_approach_looks_past_incoming_streets_but_keeps_loaded_exits() {
    struct Tracks;
    impl sop_core::play::Ground for Tracks {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn crossing_rail(&self, _: f64, _: f64, _: i32, along: [f64; 2]) -> bool {
            along[1].abs() > 0.9
        }
    }
    let pts = [[0.,0.], [20.,0.], [40.,0.], [60.,0.], [80.,0.], [20.,20.], [60.,20.], [40.,20.]];
    let street = |a: usize, b: usize, kind: &str| {
        serde_json::from_value::<RawStreetEdge>(json!({
            "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(),
            "hw":kind, "lanes":2, "width":7., "pts":[pts[a],pts[b]]
        })).unwrap()
    };
    let road = |a, b| street(a, b, "residential");
    let mut g = DriveGraph::default();
    let batch = g.add_batch(vec![
        road(0,1), road(1,2), road(2,1), road(2,3), road(3,2), road(3,4), road(4,3),
        road(1,5), road(6,3), street(2,7,"busway"),
    ]).unwrap();
    let choice = |g: &DriveGraph, main| g.next_edge(&batch.edges()[0], 0., main, true)
        .unwrap().unwrap().raw().id.clone();
    assert_eq!(choice(&g, false), "1>2");
    batch.record_shared_lanes(&Tracks);
    assert_eq!(choice(&g, false), "1>5");
    assert_eq!(choice(&g, true), "1>2");
    let exit = g.add_batch(vec![road(3,6)]).unwrap();
    assert_eq!(choice(&g, false), "1>2");
    drop(g.release(exit).unwrap());
    assert_eq!(choice(&g, false), "1>5");
}

#[test]
fn ordinary_driver_leaves_the_spojovaci_triangle_when_an_exit_is_available() {
    let node = [
        [2333.81, 3586.95],
        [2322.69, 3587.91],
        [2329.36, 3580.33],
        [2334.01, 3576.18],
    ];
    let road = |a: usize, b: usize| {
        serde_json::from_value::<RawStreetEdge>(json!({
            "id":format!("{a}>{b}"), "u":a.to_string(), "v":b.to_string(),
            "hw":"secondary", "oneway":true, "lanes":1, "width":3.75, "pts":[node[a],node[b]]
        }))
        .unwrap()
    };
    let mut g = DriveGraph::default();
    let _batch = g.add_batch(vec![road(0, 1), road(1, 2), road(2, 0)]).unwrap();
    let third = |g: &DriveGraph, main, lean, draw| {
        let mut random = || draw;
        let route = Route::new(
            g,
            g.edges()[0].clone(),
            0.,
            &mut RouteChoice { random: &mut random, pick: None },
            RouteOptions { main, lean },
            SearchLimits::default(),
        )
        .unwrap();
        let mut edges = route.legs().iter().filter_map(RouteLeg::edge);
        edges.nth(2).unwrap().raw().id.clone()
    };
    assert_eq!(third(&g, false, true, 0.), "2>0");
    let mut busway = road(2, 3);
    busway.hw = "busway".into();
    let reserved = g.add_batch(vec![busway]).unwrap();
    assert_eq!(third(&g, false, true, 0.999), "2>0");
    drop(g.release(reserved).unwrap());

    let _exit = g.add_batch(vec![road(2, 3)]).unwrap();
    assert_eq!(third(&g, false, false, 0.), "2>0");
    assert_eq!(third(&g, true, true, 0.), "2>0");
    for draw in [0., 0.25, 0.999] {
        assert_eq!(third(&g, false, true, draw), "2>3");
    }
}

#[derive(Deserialize)]
struct Fixture {
    datasets: Vec<Dataset>,
}
#[derive(Deserialize)]
struct Dataset {
    name: String,
    batches: Vec<Batch>,
    driving: Vec<Value>,
    walking: Vec<Value>,
    routes: Vec<Value>,
    #[serde(default)]
    turns: Vec<Value>,
}
#[derive(Deserialize)]
struct Batch {
    drive: Vec<RawStreetEdge>,
    walk: Vec<RawStreetEdge>,
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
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
fn driving(
    g: &DriveGraph,
    v: &Value,
    index: &Cell<usize>,
    p: Point,
    r: f64,
) -> Vec<Arc<DriveEdge>> {
    let n = index.get();
    index.set(n + 1);
    let q = &v[n];
    compare(&json!(p), &q["point"], "drive near point");
    compare(&json!(r), &q["radius"], "drive near radius");
    q["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            g.edges()
                .iter()
                .find(|e| e.serial().0 == n.as_u64().unwrap())
                .unwrap()
                .clone()
        })
        .collect()
}
fn walking(g: &WalkGraph, v: &Value, index: &Cell<usize>, p: Point, r: f64) -> Vec<Arc<WalkEdge>> {
    let n = index.get();
    index.set(n + 1);
    let q = &v[n];
    compare(&json!(p), &q["point"], "walk near point");
    compare(&json!(r), &q["radius"], "walk near radius");
    q["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            g.edges()
                .iter()
                .find(|e| e.serial().0 == n.as_u64().unwrap())
                .unwrap()
                .clone()
        })
        .collect()
}
#[test]
fn actual_source_directions_route_cursors_and_resumable_walks() {
    let fixture: Fixture =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/routing.json")).unwrap();
    for d in fixture.datasets {
        if !d.turns.is_empty() {
            let mut g = DriveGraph::default();
            let _b: Vec<_> = d
                .batches
                .iter()
                .map(|b| g.add_batch(b.drive.clone()).unwrap())
                .collect();
            for t in &d.turns {
                let edge = g
                    .edges()
                    .iter()
                    .find(|e| e.serial().0 == t["edge"].as_u64().unwrap())
                    .unwrap();
                let next = g
                    .edges()
                    .iter()
                    .find(|e| e.serial().0 == t["next"].as_u64().unwrap())
                    .unwrap();
                compare(&json!(turn_at(&g, edge, next)), &t["kind"], "turnAt");
            }
        }
        for (i, c) in d.driving.iter().enumerate() {
            let mut g = DriveGraph::default();
            let _b: Vec<_> = d
                .batches
                .iter()
                .map(|b| g.add_batch(b.drive.clone()).unwrap())
                .collect();
            let n = Cell::new(0);
            let from = Driver {
                x: c["from"]["x"].as_f64().unwrap(),
                y: c["from"]["y"].as_f64().unwrap(),
                h: c["from"]["h"].as_f64().unwrap(),
            };
            let way = find_way(
                &g,
                &mut |p, r| driving(&g, &c["near"], &n, p, r),
                from,
                [
                    c["goal"]["x"].as_f64().unwrap(),
                    c["goal"]["y"].as_f64().unwrap(),
                ],
                SearchLimits::default(),
            )
            .unwrap();
            let actual=way.as_ref().map(|w|json!({"edges":w.edges().iter().map(|e|e.serial()).collect::<Vec<_>>(),"line":w.line(),"levels":w.levels(),"turns":w.turns(),"reached":w.reached()}));
            compare(
                &json!(actual),
                &c["expected"],
                &format!("{} drive{i}", d.name),
            );
            assert_eq!(n.get(), c["near"].as_array().unwrap().len());
            n.set(0);
            let actual_way=find_way_actual(&g,&mut|p,r|driving(&g,&c["near"],&n,p,r),from,
                [c["goal"]["x"].as_f64().unwrap(),c["goal"]["y"].as_f64().unwrap()],SearchLimits::default()).unwrap();
            let actual_owned=actual_way.as_ref().map(|w|json!({"edges":w.edges().iter().map(|e|e.serial()).collect::<Vec<_>>(),"line":w.line(),"levels":w.levels(),"turns":w.turns(),"reached":w.reached()}));
            compare(&json!(actual_owned),&json!(actual),&format!("{} actual-owned drive{i}",d.name));
            assert_eq!(n.get(), c["near"].as_array().unwrap().len());
        }
        for (i, c) in d.walking.iter().enumerate() {
            for actual_owned in [false,true] {
            let mut g = WalkGraph::default();
            let mut batches: Vec<_> = d
                .batches
                .iter()
                .map(|b| g.add_batch(b.walk.clone()).unwrap())
                .collect();
            let n = Cell::new(0);
            let a = Cell::new(0);
            let t = Cell::new(0);
            let mut search = WalkingSearch::new(
                serde_json::from_value(c["from"].clone()).unwrap(),
                serde_json::from_value(c["goal"].clone()).unwrap(),
                SearchLimits::default(),
            )
            .unwrap();
            let mut steps = vec![];
            let actual = loop {
                let step = search
                    .resume(
                        &g,
                        &mut |p, r| walking(&g, &c["near"], &n, p, r),
                        &mut |pa, pb, lv| {
                            let k = a.get();
                            a.set(k + 1);
                            let call = &c["access"][k];
                            compare(&json!(pa), &call["a"], "access a");
                            compare(&json!(pb), &call["b"], "access b");
                            compare(&json!(lv), &call["level"], "access level");
                            call["result"].as_bool().unwrap()
                        },
                        &mut || {
                            let k = t.get();
                            t.set(k + 1);
                            c["clock"][k].as_f64().unwrap()
                        },
                    )
                    .unwrap();
                match step {
                    WalkingStep::Yield => {
                        steps.push("yield");
                        if c["reload"] == true && steps.len() == 1 {
                            for b in batches.drain(..) {
                                g.release(b).unwrap();
                            }
                            batches = d
                                .batches
                                .iter()
                                .map(|b| g.add_batch(b.walk.clone()).unwrap())
                                .collect();
                        }
                    }
                    WalkingStep::Complete(w) => {
                        steps.push("complete");
                        break w.as_ref().map(|w|json!({"line":w.line(),"turns":w.turns(),"reached":w.reached(),"streets":w.streets(),"nearest_path":w.nearest_path()}));
                    }
                }
            };
            let label = format!("{} walk{i} actual={actual_owned}", d.name);
            compare(&json!(actual), &c["expected"], &label);
            compare(&json!(steps), &c["steps"], &label);
            assert_eq!(
                n.get(),
                c["near"].as_array().unwrap().len(),
                "{label} near count"
            );
            assert_eq!(
                a.get(),
                c["access"].as_array().unwrap().len(),
                "{label} access count"
            );
            assert_eq!(
                t.get(),
                c["clock"].as_array().unwrap().len(),
                "{label} clock count"
            );
            }
        }
        for (i, c) in d.routes.iter().enumerate() {
            let mut g = DriveGraph::default();
            let mut batches: Vec<_> = d
                .batches
                .iter()
                .map(|b| g.add_batch(b.drive.clone()).unwrap())
                .collect();
            let random = Cell::new(0);
            let picks = Cell::new(0);
            let mut rng = || {
                let k = random.get();
                random.set(k + 1);
                c["random"][k].as_f64().unwrap()
            };
            let mut pick = |e: &DriveEdge, opts: &[Arc<DriveEdge>]| {
                let k = picks.get();
                picks.set(k + 1);
                let q = &c["picks"][k];
                compare(&json!(e.serial()), &q["edge"], "pick edge");
                compare(
                    &json!(opts.iter().map(|e| e.serial()).collect::<Vec<_>>()),
                    &q["opts"],
                    "pick opts",
                );
                q["chosen"]
                    .as_u64()
                    .map(|n| opts.iter().find(|e| e.serial().0 == n).unwrap().clone())
            };
            let mut choice = RouteChoice {
                random: &mut rng,
                pick: if c["options"]["pick"].is_null() {
                    None
                } else {
                    Some(&mut pick)
                },
            };
            let start = g
                .edges()
                .iter()
                .find(|e| e.serial().0 == c["start"].as_u64().unwrap())
                .unwrap()
                .clone();
            let mut route = Route::new(
                &g,
                start,
                3.,
                &mut choice,
                RouteOptions {
                    main: c["options"]["main"].as_bool().unwrap(),
                    lean: c["options"]["lean"].as_bool().unwrap(),
                },
                SearchLimits::default(),
            )
            .unwrap();
            for (j, event) in c["events"].as_array().unwrap().iter().enumerate() {
                match event["op"].as_str().unwrap() {
                    "start" => {}
                    "advance" => {
                        let p = route
                            .advance(&g, event["ds"].as_f64().unwrap(), &mut choice)
                            .unwrap();
                        compare(&json!(p), &event["point"], "advance point");
                    }
                    "follow" => {
                        route
                            .follow(
                                &g,
                                if event["plan"].is_null() {
                                    None
                                } else {
                                    Some(
                                        event["plan"]
                                            .as_array()
                                            .unwrap()
                                            .iter()
                                            .map(|n| {
                                                g.edges()
                                                    .iter()
                                                    .find(|e| e.serial().0 == n.as_u64().unwrap())
                                                    .unwrap()
                                                    .clone()
                                            })
                                            .collect(),
                                    )
                                },
                                &mut choice,
                            )
                            .unwrap();
                    }
                    "reload" => {
                        for b in batches.drain(..) {
                            g.release(b).unwrap();
                        }
                        batches = d
                            .batches
                            .iter()
                            .map(|b| g.add_batch(b.drive.clone()).unwrap())
                            .collect();
                        route.follow(&g, None, &mut choice).unwrap();
                    }
                    x => panic!("unknown event {x}"),
                }
                let mut out = vec![12345.; 10];
                let pieces = route.ahead(6., 150., &mut out).unwrap();
                let looks = [-1., 0., 4., 40., 400.].map(|d| {
                    let l = route.lookahead(d);
                    json!({"d":d,"p":l.p,"limit":l.limit})
                });
                let to: Vec<_> = g
                    .edges()
                    .iter()
                    .take(8)
                    .flat_map(|e| {
                        [-1., 0., 5., e.path().length()]
                            .map(|s| json!({"edge":e.serial(),"s":s,"d":route.to(e,s)}))
                    })
                    .collect();
                let legs:Vec<_>=route.legs().iter().map(|l|json!({"edge":l.edge().map(|e|e.serial()),"s0":l.start(),"s1":l.end(),"turn":l.turn(),"speed":l.speed(),"path":l.path()})).collect();
                let actual = json!({"s":route.station(),"dead":route.dead(),"ended":route.ended(),"head":route.head().serial(),"plan":route.plan().map(|p|p.iter().map(|e|e.serial()).collect::<Vec<_>>()),"legs":legs,"looks":looks,"to":to,"pieces":pieces,"out":out,"random":random.get(),"picks":picks.get()});
                compare(
                    &actual,
                    &event["expected"],
                    &format!("{} route{i} event{j}", d.name),
                );
            }
            assert_eq!(random.get(), c["random"].as_array().unwrap().len());
            assert_eq!(picks.get(), c["picks"].as_array().unwrap().len());
        }
    }
}
fn raw(id: &str, u: &str, v: &str, x: f64, y: f64) -> RawStreetEdge {
    serde_json::from_value(
        json!({"id":id,"u":u,"v":v,"pts":[[x,y],[x+10.,y]],"hw":"footway","width":2.}),
    )
    .unwrap()
}
fn spot(x: f64, y: f64) -> WalkSpot {
    WalkSpot { x, y, level: None }
}
#[test]
fn paused_searches_outputs_and_retired_edges_keep_shared_budget_until_actual_drop() {
    let budget = GraphBudget::new(GraphLimits::default());
    let mut g = WalkGraph::with_budget(budget.clone());
    let batch = g.add_batch(vec![raw("a", "a", "b", 0., 0.)]).unwrap();
    let baseline = budget.usage();
    let mut search =
        WalkingSearch::new(spot(2., 1.), spot(8., 1.), SearchLimits::default()).unwrap();
    let mut time = 0.;
    assert!(matches!(
        search
            .resume(
                &g,
                &mut |_, _| g.edges().to_vec(),
                &mut |_, _, _| true,
                &mut || {
                    time += 2.;
                    time
                }
            )
            .unwrap(),
        WalkingStep::Yield
    ));
    assert!(budget.usage().bytes > baseline.bytes);
    drop(g.release(batch).unwrap());
    assert!(g.edges().is_empty());
    assert_eq!(budget.usage().edges, 1);
    assert_eq!(budget.usage().references, 0);
    drop(search);
    assert_eq!(budget.usage().bytes, 0);
    assert_eq!(budget.usage().points, 0);
    assert_eq!(budget.usage().edges, 0);
    let batch = g.add_batch(vec![raw("a", "a", "b", 0., 0.)]).unwrap();
    let mut search =
        WalkingSearch::new(spot(2., 1.), spot(8., 1.), SearchLimits::default()).unwrap();
    let WalkingStep::Complete(Some(way)) = search
        .resume(
            &g,
            &mut |_, _| g.edges().to_vec(),
            &mut |_, _, _| true,
            &mut || 0.,
        )
        .unwrap()
    else {
        panic!("complete way")
    };
    drop(g.release(batch).unwrap());
    assert_eq!(budget.usage().edges, 0);
    assert!(budget.usage().bytes > 0);
    assert_eq!(budget.usage().points, way.line().pts().len());
    assert!(
        search
            .resume(&g, &mut |_, _| vec![], &mut |_, _, _| true, &mut || 0.)
            .is_err()
    );
    drop(way);
    assert_eq!(budget.usage().bytes, 0);
    assert_eq!(budget.usage().points, 0);
    let mut dg = DriveGraph::with_budget(budget.clone());
    let batch = dg.add_batch(vec![raw("d", "a", "b", 0., 0.)]).unwrap();
    let way = find_way(
        &dg,
        &mut |_, _| dg.edges().to_vec(),
        Driver {
            x: 2.,
            y: 0.,
            h: 0.,
        },
        [8., 0.],
        SearchLimits::default(),
    )
    .unwrap()
    .unwrap();
    drop(dg.release(batch).unwrap());
    assert_eq!(budget.usage().edges, 1);
    assert!(budget.usage().bytes > 0);
    drop(way);
    assert_eq!(budget.usage().edges, 0);
    assert_eq!(budget.usage().bytes, 0);
}
#[test]
fn defensive_caps_foreign_callbacks_clock_errors_and_cancel_return_all_reservations() {
    let budget = GraphBudget::new(GraphLimits::default());
    let mut g = DriveGraph::with_budget(budget.clone());
    let _batch = g
        .add_batch(vec![
            raw("a", "a", "b", 0., 0.),
            raw("b", "b", "c", 10., 0.),
        ])
        .unwrap();
    let before = budget.usage();
    for limits in [
        SearchLimits {
            nodes: 0,
            ..SearchLimits::default()
        },
        SearchLimits {
            heap_entries: 0,
            ..SearchLimits::default()
        },
        SearchLimits {
            line_points: 1,
            ..SearchLimits::default()
        },
        SearchLimits {
            bytes: 1,
            ..SearchLimits::default()
        },
        SearchLimits {
            bytes: usize::MAX,
            ..SearchLimits::default()
        },
    ] {
        assert!(
            find_way(
                &g,
                &mut |_, _| g.edges().to_vec(),
                Driver {
                    x: 2.,
                    y: 0.,
                    h: 0.
                },
                [18., 0.],
                limits
            )
            .is_err()
        );
        assert_eq!(budget.usage().bytes, before.bytes);
        assert_eq!(budget.usage().points, before.points);
    }
    let mut foreign = DriveGraph::with_budget(budget.clone());
    let _f = foreign
        .add_batch(vec![raw("foreign", "f", "g", 0., 0.)])
        .unwrap();
    assert!(
        find_way(
            &g,
            &mut |_, _| foreign.edges().to_vec(),
            Driver {
                x: 2.,
                y: 0.,
                h: 0.
            },
            [18., 0.],
            SearchLimits::default()
        )
        .is_err()
    );
    let mut wg = WalkGraph::with_budget(budget.clone());
    let _w = wg.add_batch(vec![raw("a", "a", "b", 0., 0.)]).unwrap();
    let baseline = budget.usage().bytes;
    let mut search =
        WalkingSearch::new(spot(2., 0.), spot(8., 0.), SearchLimits::default()).unwrap();
    assert!(
        search
            .resume(
                &wg,
                &mut |_, _| wg.edges().to_vec(),
                &mut |_, _, _| true,
                &mut || f64::NAN
            )
            .is_err()
    );
    assert_eq!(budget.usage().bytes, baseline);
    let mut search =
        WalkingSearch::new(spot(2., 0.), spot(8., 0.), SearchLimits::default()).unwrap();
    let mut time = 0.;
    assert!(matches!(
        search
            .resume(
                &wg,
                &mut |_, _| wg.edges().to_vec(),
                &mut |_, _, _| true,
                &mut || {
                    time += 2.;
                    time
                }
            )
            .unwrap(),
        WalkingStep::Yield
    ));
    let other = WalkGraph::with_budget(budget.clone());
    assert!(
        search
            .resume(&other, &mut |_, _| vec![], &mut |_, _, _| true, &mut || 0.)
            .is_err()
    );
    assert_eq!(budget.usage().bytes, baseline);
    let tiny = GraphBudget::new(GraphLimits {
        bytes: 1024,
        ..GraphLimits::default()
    });
    let empty = DriveGraph::with_budget(tiny.clone());
    let called = Cell::new(false);
    assert!(
        find_way(
            &empty,
            &mut |_, _| {
                called.set(true);
                vec![]
            },
            Driver {
                x: 0.,
                y: 0.,
                h: 0.
            },
            [1., 0.],
            SearchLimits::default()
        )
        .is_err()
    );
    assert!(!called.get());
    assert_eq!(tiny.usage().bytes, 0);
    let before=budget.usage().bytes;
    let references=budget.reserve_memory(std::mem::size_of::<Vec<Arc<WalkEdge>>>()+std::mem::size_of_val(wg.edges())).unwrap();
    let mut actual=WalkingSearch::new_actual(&budget,spot(2.,0.),spot(8.,0.),SearchLimits::default()).unwrap();
    let prepaid=budget.usage().bytes;
    let wrong=WalkGraph::default();called.set(false);
    assert!(matches!(actual.resume(&wrong,&mut|_,_|{called.set(true);vec![]},&mut|_,_,_|{called.set(true);true},&mut||{called.set(true);0.}),Err(NetworkError::Invalid("foreign walking allocation budget"))));
    assert!(!called.get());assert_eq!(budget.usage().bytes,prepaid);assert_eq!(wrong.budget().usage().bytes,0);
    let mut clock=0.;
    assert!(matches!(actual.resume(&wg,&mut|_,_|wg.edges().to_vec(),&mut|_,_,_|true,&mut||{clock+=2.;clock}).unwrap(),WalkingStep::Yield));
    drop(actual);drop(references);assert_eq!(budget.usage().bytes,before,"yielded actual query cancellation refunds every owned obligation");
    let exhausted=budget.reserve_memory(budget.limits().bytes-before).unwrap();
    assert!(WalkingSearch::new_actual(&budget,spot(2.,0.),spot(8.,0.),SearchLimits::default()).is_err());
    assert_eq!(budget.usage().bytes,budget.limits().bytes);drop(exhausted);assert_eq!(budget.usage().bytes,before);
}
#[test]
fn route_plans_retained_twins_and_zero_length_cycles_have_explicit_lifecycle_gates() {
    let budget = GraphBudget::new(GraphLimits::default());
    let mut g = DriveGraph::with_budget(budget.clone());
    let batch = g
        .add_batch(vec![
            raw("a", "a", "b", 0., 0.),
            raw("b", "b", "c", 10., 0.),
        ])
        .unwrap();
    let baseline = budget.usage().bytes;
    let mut random = || 0.;
    let mut choice = RouteChoice {
        random: &mut random,
        pick: None,
    };
    let start = g.edges()[0].clone();
    let next = g.edges()[1].clone();
    let mut route = Route::new(
        &g,
        start.clone(),
        0.,
        &mut choice,
        RouteOptions::default(),
        SearchLimits {
            route_plan: 0,
            ..SearchLimits::default()
        },
    )
    .unwrap();
    let legs = route.legs().len();
    assert!(
        route
            .follow(&g, Some(vec![next.clone()]), &mut choice)
            .is_err()
    );
    assert_eq!(route.legs().len(), legs);
    let foreign = DriveGraph::default();
    assert!(route.advance(&foreign, 0., &mut choice).is_err());
    drop(g.release(batch).unwrap());
    assert_eq!(budget.usage().edges, 2);
    drop(route);
    drop(start);
    drop(next);
    assert_eq!(budget.usage().bytes, 0);
    assert!(baseline > 0);
    let mut zero = raw("zero", "z", "z", 0., 0.);
    zero.pts[1] = zero.pts[0];
    let _z = g.add_batch(vec![zero]).unwrap();
    let mut route = Route::new(
        &g,
        g.edges()[0].clone(),
        0.,
        &mut choice,
        RouteOptions::default(),
        SearchLimits {
            route_transitions: 8,
            ..SearchLimits::default()
        },
    )
    .unwrap();
    // Actual source advance(1) loops forever on this malformed cyclic geometry.
    assert!(matches!(
        route.advance(&g, 1., &mut choice),
        Err(NetworkError::Limit("route transitions"))
    ));
    // After eight transitions the narrow lookahead is full again.
    assert_eq!(route.legs().iter().filter(|l| l.edge().is_some()).count(), 16);
    assert_eq!(route.legs().len(), 31);
}
// Real R167 Drive here request; optional local data, no network or new corpus.
#[test]
#[ignore="requires actual Ujezd map via SOP_POLICE_ROUTE_DATA"]
fn actual_ujezd_source_directions_fit_captured_browser_headroom(){
    let path=std::env::var("SOP_POLICE_ROUTE_DATA").expect("actual Ujezd data path");
    let path=std::path::Path::new(&path);
    let index:Value=serde_json::from_slice(&std::fs::read(path.join("index.json")).unwrap()).unwrap();
    let budget=GraphBudget::new(GraphLimits{bytes:32*1024*1024,..Default::default()});
    let mut drive=DriveGraph::with_budget(budget.clone());let mut walk=WalkGraph::with_budget(budget.clone());
    let mut rows=Vec::new();
    for t in index["tiles"].as_array().unwrap(){
        let ij=[t[0].as_i64().unwrap() as i32,t[1].as_i64().unwrap() as i32];
        let json:Value=serde_json::from_slice(&std::fs::read(path.join(format!("tiles/{}_{}.json",ij[0],ij[1]))).unwrap()).unwrap();
        rows.push((ij,drive.add_batch(serde_json::from_value(json["drive"].clone()).unwrap()).unwrap(),walk.add_batch(serde_json::from_value(json["walk"].clone()).unwrap()).unwrap()));
    }
    assert_eq!((drive.edges().len(),walk.edges().len()),(352,1873));
    // Original map edge polylines retain14330 points. The captured14950
    // is the shared total including other live routing owners; their bytes
    // remain represented by the exact remaining-credit pressure below.
    assert_eq!(budget.usage().points,14330);assert_eq!(budget.usage().references,2468);
    let origin=[index["origin"][0].as_f64().unwrap(),index["origin"][1].as_f64().unwrap()];
    let size=index["tile"].as_f64().unwrap();
    let from=Driver{x:-4.364189100183233,y:-185.33939892836185,h:-1.5346903829135798};
    let goal=[-67.22220343600755,130.31715132327764];
    let limits=SearchLimits{nodes:8192,heap_entries:16384,bytes:4*1024*1024,line_points:8192,route_plan:1024,route_transitions:4096};
    let baseline=budget.usage().bytes;
    // Same typed caller allowance as NearbyTiles(4096), plus the two callback
    // loan headers. Actual reference payload is separately paid before clone.
    let workspace=4096*std::mem::size_of::<(f64,[i32;2])>()+std::mem::size_of::<Vec<(f64,[i32;2])>>()+std::mem::size_of::<usize>()+std::mem::size_of::<[Option<GraphMemory>;2]>();
    let query=|room:usize,actual:bool|{
        let pressure=budget.reserve_memory(budget.limits().bytes-baseline-room).unwrap();
        let workspace=budget.reserve_memory(workspace)?;
        let mut loans:[Option<GraphMemory>;2]=[None,None];let mut call=0;
        let mut provider_error=None;
        let mut near=|p:Point,r:f64|{
            let lo=[((p[0]-r+origin[0])/size).floor() as i32,((p[1]-r+origin[1])/size).floor() as i32];
            let hi=[((p[0]+r+origin[0])/size).floor() as i32,((p[1]+r+origin[1])/size).floor() as i32];
            let mut selected=rows.iter().filter_map(|(ij,d,_)|{
                let dist=(((f64::from(ij[0])+0.5)*size-origin[0]-p[0]).hypot((f64::from(ij[1])+0.5)*size-origin[1]-p[1])-size*0.71).max(0.);
                (ij[0]>=lo[0]&&ij[0]<=hi[0]&&ij[1]>=lo[1]&&ij[1]<=hi[1]&&dist<=r).then_some((dist,*ij,d))
            }).collect::<Vec<_>>();
            selected.sort_unstable_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let n=selected.iter().map(|(_,_,d)|d.edges().len()).sum::<usize>();
            let memory=match budget.reserve_memory(n*std::mem::size_of::<Arc<DriveEdge>>()+std::mem::size_of::<Vec<Arc<DriveEdge>>>()) {Ok(p)=>p,Err(e)=>{provider_error=Some(e);return Vec::new();}};
            loans[call]=Some(memory);call+=1;
            { let mut out=Vec::with_capacity(n);out.extend(selected.into_iter().flat_map(|(_,_,d)|d.edges().iter().cloned()));assert_eq!(out.capacity(),n);out }
        };
        let result=if actual{find_way_actual(&drive,&mut near,from,goal,limits)}else{find_way(&drive,&mut near,from,goal,limits)};
        drop(loans);drop(workspace);drop(pressure);
        if let Some(e)=provider_error{return Err(e);}
        result
    };
    assert!(matches!(query(408_131,false),Err(NetworkError::Limit("retained graph budget"))));
    assert_eq!(budget.usage().bytes,baseline);
    let signature=|way:&DriveWay|json!({"edges":way.edges().iter().map(|e|e.serial()).collect::<Vec<_>>(),"line":way.line(),"levels":way.levels(),"turns":way.turns(),"reached":way.reached()});
    let historical=query(16*1024*1024,false).unwrap().unwrap();let expected=signature(&historical);drop(historical);
    let way=query(408_131,true).unwrap().unwrap();assert!(way.reached());assert_eq!(signature(&way),expected);
    let retained=budget.usage().bytes-baseline;
    // Replanning keeps the real accepted output alive while the candidate is
    // built; a refused candidate must not change or refund the accepted Way.
    let candidate=query(408_131,true).unwrap().unwrap();assert_eq!(signature(&candidate),expected);
    drop(candidate);assert_eq!(budget.usage().bytes,baseline+retained);
    assert!(matches!(query(retained+workspace+4096+128,true),Err(NetworkError::Limit(_))));
    assert_eq!(signature(&way),expected);assert_eq!(budget.usage().bytes,baseline+retained);
    drop(way);assert_eq!(budget.usage().bytes,baseline);
    let mut lo=workspace;let mut hi=408_131;
    while lo<hi{let mid=lo+(hi-lo)/2;match query(mid,true){Ok(Some(way))=>{assert_eq!(signature(&way),expected);drop(way);hi=mid;},Err(NetworkError::Limit(_))=>lo=mid+1,other=>panic!("unexpected actual query {other:?}")};assert_eq!(budget.usage().bytes,baseline);}
    println!("actual R167 Ujezd Source UI: complete minimum peak={lo} B, escaping output={retained} B, captured room=408131 B, workspace={workspace} B");
    assert!(query(lo-1,true).is_err());assert_eq!(budget.usage().bytes,baseline);
    // Same real map and Vsehrdova pin for the on-foot consumer. Begin at the
    // authored footway endpoint nearest the genuine Original startup foot;
    // only roundoff-equivalent zero-length connectors are admitted here.
    // Native's strict World support/clearance callback remains unchanged.
    let start_edge=walk.edges().iter().find(|e|e.raw().id=="3974477228>8916155339>0").unwrap();
    let from_foot=*start_edge.raw().pts.last().unwrap();assert_eq!(from_foot,[-7.92,-164.34]);
    let foot=WalkSpot{x:from_foot[0],y:from_foot[1],level:Some(0)};
    let pin=WalkSpot{x:goal[0],y:goal[1],level:None};
    let walk_workspace=workspace+8192+std::mem::size_of::<WalkingSearch>();
    let walk_query=|room:usize,actual:bool|{
        let pressure=budget.reserve_memory(budget.limits().bytes-baseline-room).unwrap();
        let workspace=budget.reserve_memory(walk_workspace)?;
        let mut loans:[Option<GraphMemory>;2]=[None,None];let mut calls=0;let mut provider_error=None;
        let mut search=if actual{WalkingSearch::new_actual(&budget,foot,pin,limits)}else{WalkingSearch::new(foot,pin,limits)}?;
        let mut clock=0.;let mut clocks=0;let mut accesses=0;let mut yields=0;
        let mut output=None;
        for _ in 0..256{
            let step=search.resume(&walk,&mut|p,r|{
                let lo=[((p[0]-r+origin[0])/size).floor() as i32,((p[1]-r+origin[1])/size).floor() as i32];
                let hi=[((p[0]+r+origin[0])/size).floor() as i32,((p[1]+r+origin[1])/size).floor() as i32];
                let mut selected=rows.iter().filter_map(|(ij,_,w)|{
                    let dist=(((f64::from(ij[0])+0.5)*size-origin[0]-p[0]).hypot((f64::from(ij[1])+0.5)*size-origin[1]-p[1])-size*0.71).max(0.);
                    (ij[0]>=lo[0]&&ij[0]<=hi[0]&&ij[1]>=lo[1]&&ij[1]<=hi[1]&&dist<=r).then_some((dist,*ij,w))
                }).collect::<Vec<_>>();
                selected.sort_unstable_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let n=selected.iter().map(|(_,_,w)|w.edges().len()).sum::<usize>();
                let memory=match budget.reserve_memory(n*std::mem::size_of::<Arc<WalkEdge>>()+std::mem::size_of::<Vec<Arc<WalkEdge>>>()){Ok(m)=>m,Err(e)=>{provider_error=Some(e);return Vec::new();}};
                loans[calls]=Some(memory);calls+=1;
                let mut out=Vec::with_capacity(n);out.extend(selected.into_iter().flat_map(|(_,_,w)|w.edges().iter().cloned()));assert_eq!(out.capacity(),n);out
            },&mut|a,b,_|{accesses+=1;(a[0]-b[0]).hypot(a[1]-b[1])<1e-8},&mut||{clocks+=1;clock+=2.;clock});
            if let Some(e)=provider_error.take(){return Err(e);}
            match step?{WalkingStep::Yield=>yields+=1,WalkingStep::Complete(way)=>{output=Some(way);break;}}
        }
        drop(search);drop(loans);drop(workspace);drop(pressure);
        output.map(|w|(w,[yields,accesses,clocks])).ok_or(NetworkError::Limit("actual walking fixture slices"))
    };
    let walk_signature=|way:&WalkingWay|json!({"line":way.line(),"turns":way.turns(),"reached":way.reached(),"nearest_path":way.nearest_path(),"streets":way.streets()});
    assert!(matches!(walk_query(408_131,false),Err(NetworkError::Limit("retained graph budget"))));assert_eq!(budget.usage().bytes,baseline);
    let (old,events)=walk_query(16*1024*1024,false).unwrap();let old=old.expect("real authored Ujezd walking route");let expected=walk_signature(&old);drop(old);assert_eq!(budget.usage().bytes,baseline);
    let old_drive=query(408_131,true).unwrap().unwrap();
    let (new_walk,_)=walk_query(408_131,true).unwrap();let new_walk=new_walk.unwrap();assert_eq!(walk_signature(&new_walk),expected);
    drop(new_walk);assert_eq!(budget.usage().bytes,baseline+retained);drop(old_drive);assert_eq!(budget.usage().bytes,baseline,"Drive to Walk mode handoff refunds both real output owners");
    let (way,actual_events)=walk_query(408_131,true).unwrap();let way=way.unwrap();assert_eq!(walk_signature(&way),expected);assert_eq!(actual_events,events);assert!(events[0]>0,"real resumable search");
    let walk_retained=budget.usage().bytes-baseline;
    let (candidate,_)=walk_query(408_131,true).unwrap();let candidate=candidate.unwrap();assert_eq!(walk_signature(&candidate),expected);drop(candidate);assert_eq!(budget.usage().bytes,baseline+walk_retained);
    assert!(matches!(walk_query(walk_retained+walk_workspace+4096+128,true),Err(NetworkError::Limit(_))));assert_eq!(walk_signature(&way),expected);assert_eq!(budget.usage().bytes,baseline+walk_retained);
    drop(way);assert_eq!(budget.usage().bytes,baseline);
    let mut lo=walk_workspace;let mut hi=408_131;
    while lo<hi{let mid=lo+(hi-lo)/2;match walk_query(mid,true){Ok((Some(way),events))=>{assert_eq!(walk_signature(&way),expected);assert_eq!(events,actual_events);drop(way);hi=mid;},Err(NetworkError::Limit(_))=>lo=mid+1,other=>panic!("unexpected actual walking query {other:?}")};assert_eq!(budget.usage().bytes,baseline);}
    println!("actual Ujezd walking UI: minimum peak={lo} B, retained={walk_retained} B, current+candidate={} B, workspace={walk_workspace} B, events={events:?}",lo+walk_retained);
    assert!(walk_query(lo-1,true).is_err());assert_eq!(budget.usage().bytes,baseline);

}
