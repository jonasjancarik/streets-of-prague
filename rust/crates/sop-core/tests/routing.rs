use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{network::*, routing::*};
use std::{cell::Cell, sync::Arc};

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
        }
        for (i, c) in d.walking.iter().enumerate() {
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
            let label = format!("{} walk{i}", d.name);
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
    assert!(route.legs().len() <= 9);
}
