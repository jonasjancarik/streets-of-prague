use super::*;
use serde_json::{Value, json};
use std::cell::Cell;

// Recorded at 318883.017, duty 1798740509606-20740. Replay two
// decisions on the surveyed approaches with the reconstructed nine
// reservation samples. Both vehicles have reached the same exit.
#[test]
#[ignore = "uses the installed native Praha bank"]
fn actual_ohrada_car_stopped_for_a_bicycle_keeps_the_exit_open_for_it() {
    let dir = std::env::var_os("SOP_ACTUAL_PRAHA").unwrap();
    let tile: Value = serde_json::from_slice(
        &std::fs::read(std::path::Path::new(&dir).join("tiles/71_66.json")).unwrap(),
    ).unwrap();
    let roads = ["25973396>25973398>0", "21673418>25973398>0", "25973398>29527233>0"]
        .map(|id| tile["drive"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap());
    let mut graph = DriveGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!(roads)).unwrap()).unwrap();
    for reversed in [false, true] {
        for (blocked, red) in [(false, false), (true, false), (true, true)] {
            let ids = CityIds::new(graph.budget(), 4).unwrap();
            let mut traffic = Traffic::new(&graph, ids, TrafficLimits::default()).unwrap();
            for (edge, s, x, y, h) in [
                (0, 4.09117267, 680.909747, 3562.550344, -2.895681),
                (1, 2.05292839, 680.271108, 3558.542843, 1.704178),
            ] {
                seed_agent(&mut traffic, &graph, &json!({
                    "kind":"hatch","edge":edge,"s":0,"speed":0,"plan":[2]
                }), &mut || 0.5);
                let a = traffic.agents.last_mut().unwrap();
                let d = a.route.legs()[0].end() + s;
                let here = a.route.advance(&graph, d, &mut RouteChoice {
                    random: &mut || 0.5, pick: None,
                }).unwrap();
                assert!((here.ang - [-2.89742150, 1.64260903][edge]).abs() < 1e-6,
                    "{here:?} {d} {}", a.route.station());
                if edge == 0 {
                    a.vehicle.car = Car::from_two_wheel(crate::two_wheel::Kind::Bike, x, y, h).unwrap();
                } else {
                    a.vehicle.car.x = x;
                    a.vehicle.car.y = y;
                    a.vehicle.car.h = h;
                }
            }
            if reversed { traffic.agents.reverse(); }
            traffic.prepare_controller(&graph, ControllerLimits::default()).unwrap();
            let through = traffic.agents[usize::from(reversed)].vehicle.id();
            let key = CarKey(through.encoded());
            let mut inputs = ControllerInputs {
                near: &mut |_, _, buffer| {
                    if blocked {
                        buffer.push(Obstacle {
                            x: 680.201709, y: 3562.372632, z: Some(0.), r: 0.42,
                            vx: 0., vy: 0., kind: ObstacleKind::Car,
                            car_key: Some(key), piece_key: None,
                        })?;
                    }
                    Ok(())
                },
                parked_cars: None, external_cars: &[], emergencies: &[],
                signals: SignalProvider::Street {
                    lights: Some(&mut |route, _, _, _| {
                        let held = red && route.legs()[0].turn().unwrap() < 0.1;
                        Ok(SignalAhead {
                            distance: if held { 0. } else { f64::INFINITY }, held,
                        })
                    }),
                    rail_queue: &mut |a, _| Ok((a.vehicle.id() != through).then(|| {
                        entry::Entry::Clearing {
                            level: 0,
                            path: [
                                [679.54331, 3550.08435],
                                [679.47028, 3551.87730],
                                [679.72317, 3553.65945],
                                [679.97607, 3555.44159],
                                [680.31150, 3557.20856],
                                [680.35711, 3558.99728],
                                [679.53041, 3560.53728],
                                [677.91168, 3561.22603],
                                [676.11928, 3561.23845],
                            ],
                        }
                    })),
                    rail_aim: &|_, _, _, _| None,
                },
            };
            for tick in 0..2 {
                let speed = Cell::new(None);
                traffic.update_observed(
                    &graph, 1. / 60., &mut inputs, &mut || 0.5,
                    &mut |_| true, &mut |_| false,
                    Some(&|a, d| {
                        if a.vehicle.id() == through {
                            speed.set(Some((d.target, d.rail_queue)));
                        } else if blocked {
                            assert_eq!(d.blocker.and_then(|o| o.car_key), Some(key), "{d:?}");
                            assert!((d.gap - 1.435).abs() < 0.02, "{d:?}");
                            assert!(d.before_obstacle > 0.3 && d.after_obstacle < 0.3, "{d:?}");
                        }
                    }),
                ).unwrap();
                if tick == 1 {
                    let (target, line) = speed.get().unwrap();
                    assert_eq!(line, (!blocked).then_some(0.), "blocked {blocked} red {red}");
                    assert_eq!(target > 0.3, blocked && !red, "target {target}");
                }
            }
        }
    }
}

#[test]
fn guarded_readiness_preserves_every_private_controller_timer_and_route_without_rng() {
    let fixture: Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/traffic-controller.json"
    ))
    .unwrap();
    let c = &fixture["cases"][0];
    let d = &c["definition"];
    let mut g = DriveGraph::default();
    let _receipt = g
        .add_batch(serde_json::from_value(d["roads"].clone()).unwrap())
        .unwrap();
    let ids = CityIds::new(g.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&g, ids.clone(), TrafficLimits::default()).unwrap();
    let mut n = 0;
    let mut rng = || {
        let value = c["random"][n].as_f64().unwrap_or(0.5);
        n += 1;
        value
    };
    for a in d["agents"].as_array().unwrap() {
        seed_agent(&mut traffic, &g, a, &mut rng);
    }
    traffic
        .prepare_controller(&g, ControllerLimits::default())
        .unwrap();
    // Nonzero existing timer state makes a skipped/reset controller observable.
    for a in &mut traffic.agents {
        a.controller.heard = Some(2.);
        a.controller.wait = Some(3.);
        a.controller.beep = Some(4.);
        a.controller.honks = Some(5);
        a.controller.around = Some(6.);
    }
    let mut expected: Vec<Value> = traffic.agents.iter().map(snapshot).collect();
    for a in &mut expected {
        a["car"][3] = serde_json::json!(0.);
        a["car"][4] = serde_json::json!(0.);
        a["speed"] = serde_json::json!(0.);
        a["braking"] = serde_json::json!(true);
    }
    let mut near = |_, _, _: &mut ObstacleBuffer| panic!("held actor queried motion obstacles");
    let mut inputs = ControllerInputs {
        near: &mut near,
        parked_cars:None, external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    let events = traffic
        .update_guarded(
            &g,
            0.05,
            &mut inputs,
            &mut || panic!("held actor used RNG"),
            &mut |_| false,
        )
        .unwrap();
    assert!(events.is_empty());
    assert_eq!(
        traffic.agents.iter().map(snapshot).collect::<Vec<_>>(),
        expected
    );
    for a in &traffic.agents {
        assert!(ids.is_live(a.vehicle.id()));
    }
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
            "{path}: {a}!={b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path} count");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path} fields");
            for (k, a) in a {
                compare(a, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn snapshot(a: &Agent) -> Value {
    let c = &a.vehicle.car;
    let ctrl = &a.controller;
    let legs:Vec<_>=a.route.legs().iter().map(|l|json!({"edge":l.edge().map(|e|e.serial()),"s0":l.start(),"s1":l.end(),"turn":l.turn(),"speed":l.speed(),"path":l.path()})).collect();
    let mut pass: Vec<_> = ctrl
        .sides
        .iter()
        .map(|(k, v)| {
            let id = match k {
                PassKey::Car(c) => json!(c.0),
                PassKey::Piece(p) => json!(p),
                PassKey::PlayerFoot => json!("foot"),
            };
            (id, *v)
        })
        .collect();
    pass.sort_by_key(|v| match &v.0 {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    });
    json!({"key":a.vehicle.id().encoded(),"car":[c.x,c.y,c.h,c.vx,c.vy,c.w],"braking":c.braking,"speed":a.speed,"cruise":a.cruise,"stuck":a.stuck,"jam":a.jam,"ignore":a.ignore,"off":a.off,"off_v":a.off_v,"notice":a.notice,"heard":ctrl.heard,"wait":ctrl.wait,"beep":ctrl.beep,"honks":ctrl.honks,"around":ctrl.around,"for_tram":ctrl.for_tram,"road_level":a.vehicle.support.road_level,"grounded":a.vehicle.support.grounded,"route":{"s":a.route.station(),"head":a.route.head().serial(),"dead":a.route.dead(),"ended":a.route.ended(),"legs":legs},"pass":pass})
}
fn seed_agent(t: &mut Traffic, g: &DriveGraph, d: &Value, r: &mut dyn FnMut() -> f64) {
    let edge = g.edges()[d["edge"].as_u64().unwrap() as usize].clone();
    let mut route = Route::new(
        g,
        edge,
        d["s"].as_f64().unwrap(),
        &mut RouteChoice {
            random: r,
            pick: None,
        },
        RouteOptions::default(),
        SearchLimits::default(),
    )
    .unwrap();
    if let Some(plan) = d["plan"].as_array() {
        route
            .follow(
                g,
                Some(
                    plan.iter()
                        .map(|n| g.edges()[n.as_u64().unwrap() as usize].clone())
                        .collect(),
                ),
                &mut RouteChoice {
                    random: r,
                    pick: None,
                },
            )
            .unwrap();
    }
    let p = route.legs()[0].path().at(route.station());
    let body = BODIES
        .iter()
        .find(|b| b.kind == d["kind"].as_str().unwrap())
        .unwrap();
    let (profile, paint) = constructor_profile(body, r).unwrap();
    let mut car = Car::from_profile(profile, p.x, p.y, p.ang).unwrap();
    let speed = d["speed"].as_f64().unwrap();
    car.vx = p.ang.cos() * speed;
    car.vy = p.ang.sin() * speed;
    let mut support = Support::default();
    support.height = Some(d["gz"].as_f64().unwrap_or(0.));
    let vehicle = CityVehicle {
        cabin: super::super::CabinProvenance::Unknown,
        identity: t.ids.allocate().unwrap(),
        car,
        support,
        paint: paint.into(),
        _allocation: g.budget().reserve_owned(0, 8192).unwrap(),
    };
    t.agents.push(Agent {
        vehicle,
        route,
        speed,
        cruise: 0.95 + sample(r).unwrap() * 0.25,
        stuck: 0.,
        jam: 0.,
        ignore: 0.,
        off: 0.,
        off_v: None,
        notice: None,
        controller: Default::default(),
        kerb:None,
        bus:None,hired:false,refuse:None,police_birth_step:false,
    });
}
// ce295e034 scripts/check-traffic-queues.mjs, Poděbradská, unsplit case.
// Keep the original three circles under one identity across the junction.
fn parked_exit(sharp: bool) {
    let mut roads = json!([
        {"id":"158745650>292561781>0","u":"158745650","v":"292561781",
         "pts":[[4597.16,5010.25],[4578.71,5003.17],[4570.07,5000.13],
                [4565.62,4998.45],[4562.54,4997.35],[4561.49,4996.97],
                [4556.84,4995.3],[4548.4,4992.42],[4526.27,4986.41]],
         "kerb":[4.11,3.75],"maxspeed":50,"width":7.5,"lanes":2,"hw":"primary","oneway":true},
        {"id":"292561781>344315330>0","u":"292561781","v":"344315330",
         "pts":[[4526.27,4986.41],[4479.97,4969.29],[4477.27,4968.29],[4459.41,4961.59]],
         "kerb":[3.42,5.63],"maxspeed":50,"width":10.75,"lanes":3,"hw":"primary","oneway":true}
    ]);
    if sharp {
        roads[1]["pts"] = json!([[4526.27,4986.41],[4486.27,4926.41]]);
    }
    let mut g = DriveGraph::default();
    let _batch = g.add_batch(serde_json::from_value(roads).unwrap()).unwrap();
    let ids = CityIds::new(g.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&g, ids, TrafficLimits::default()).unwrap();
    let mut rng = || 0.5;
    let driver = json!({"kind":"sedan","edge":0,"s":30,"speed":12,"plan":[1]});
    seed_agent(&mut traffic, &g, &driver, &mut rng);
    traffic.prepare_controller(&g, ControllerLimits::default()).unwrap();
    let p = g.edges()[1].path().at(10.);
    let parked = ExternalCar {
        key: CarKey(2), mode: CarMode::Loose, h: p.ang,
        length: 4.6, working: false, bin_round: false,
    };
    let circles = [-1.37, 0., 1.37].map(|d| Obstacle {
        x: p.x + d * p.ang.cos() + 0.1 * p.ang.sin(),
        y: p.y + d * p.ang.sin() - 0.1 * p.ang.cos(),
        z: Some(0.), r: 0.93, vx: 0., vy: 0., kind: ObstacleKind::Car,
        car_key: Some(parked.key), piece_key: None,
    });
    let mut near = |_, _, out: &mut ObstacleBuffer| {
        for circle in circles {
            out.push(circle)?;
        }
        Ok(())
    };
    let mut inputs = ControllerInputs {
        near: &mut near, parked_cars: None, external_cars: &[parked],
        emergencies: &[], signals: SignalProvider::Absent,
    };
    let mut chose_on_approach = false;
    for _ in 0..35 * 60 {
        traffic.update(&g, 1. / 60., &mut inputs, &mut rng).unwrap();
        let Some(a) = traffic.agents.first() else { break };
        if current_id(a) == Some("158745650>292561781>0") {
            chose_on_approach |= a.controller.sides.contains_key(&PassKey::Car(parked.key));
        } else if sharp {
            assert!(!chose_on_approach, "must not pass through a sharp turn");
            return;
        }
        if !sharp {
            let car = &a.vehicle.car;
            for offset in a.vehicle.collision_offsets() {
                let x = car.x + offset * car.h.cos();
                let y = car.y + offset * car.h.sin();
                for o in circles {
                    assert!((x - o.x).hypot(y - o.y) >= a.vehicle.collision_radius() + o.r);
                }
            }
        }
    }
    assert!(chose_on_approach, "choose a passing side on the incoming lane");
    assert!(traffic.agents.is_empty(), "driver must finish the route");
}

#[test]
fn podebradska_passes_loose_car_before_straight_junction() {
    parked_exit(false);
}

#[test]
fn sharp_turn_limits_loose_car_passing_to_current_road() {
    parked_exit(true);
}

#[test]
fn actual_source_ordinary_controller_keeps_frozen_obstacles_and_live_reference_order() {
    let fixture: Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/traffic-controller.json"
    ))
    .unwrap();
    for c in fixture["cases"].as_array().unwrap() {
        let d = &c["definition"];
        let label = d["name"].as_str().unwrap();
        let mut g = DriveGraph::default();
        let _receipt = g
            .add_batch(serde_json::from_value(d["roads"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(g.budget(), 1024).unwrap();
        let mut traffic = Traffic::new(&g, ids, TrafficLimits::default()).unwrap();
        let draws = Cell::new(0);
        let mut rng = || {
            let n = draws.get();
            draws.set(n + 1);
            c["random"][n].as_f64().unwrap()
        };
        for a in d["agents"].as_array().unwrap() {
            seed_agent(&mut traffic, &g, a, &mut rng);
        }
        compare(
            &json!(traffic.agents.iter().map(snapshot).collect::<Vec<_>>()),
            &c["initial"],
            label,
        );
        assert_eq!(draws.get(), c["initialDraws"].as_u64().unwrap() as usize);
        traffic
            .prepare_controller(&g, ControllerLimits::default())
            .unwrap();
        let external: Vec<ExternalCar> = c["external"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| serde_json::from_value(v.clone()).unwrap())
            .collect();
        for (frame, row) in c["rows"].as_array().unwrap().iter().enumerate() {
            let dt = 1. / 60.;
            let time = frame as f64 * dt;
            let active = d["release"].as_f64().is_none_or(|t| time < t);
            let mut obstacles = vec![];
            for a in &traffic.agents {
                let car = &a.vehicle.car;
                let fx = car.h.cos();
                let fy = car.h.sin();
                for offset in a.vehicle.collision_offsets() {
                    obstacles.push(Obstacle {
                        x: car.x + fx * offset,
                        y: car.y + fy * offset,
                        z: a.vehicle.support.height,
                        r: a.vehicle.collision_radius(),
                        vx: car.vx,
                        vy: car.vy,
                        kind: ObstacleKind::Car,
                        car_key: Some(CarKey(a.vehicle.id().encoded())),
                        piece_key: None,
                    });
                }
            }
            if active {
                for e in c["external"].as_array().unwrap() {
                    for p in e["circles"].as_array().unwrap() {
                        obstacles.push(Obstacle {
                            x: p[0].as_f64().unwrap(),
                            y: p[1].as_f64().unwrap(),
                            z: e["z"].as_f64(),
                            r: e["r"].as_f64().unwrap(),
                            vx: e["vx"].as_f64().unwrap(),
                            vy: e["vy"].as_f64().unwrap(),
                            kind: serde_json::from_value(e["kind"].clone()).unwrap(),
                            car_key: Some(CarKey(e["key"].as_u64().unwrap())),
                            piece_key: None,
                        });
                    }
                }
                for e in d["extra"].as_array().into_iter().flatten() {
                    obstacles.push(serde_json::from_value(e.clone()).unwrap());
                }
            }
            let emergency: Vec<Emergency> =
                d["emergency"].as_object().map_or_else(Vec::new, |_| {
                    let mut q: Emergency = serde_json::from_value(d["emergency"].clone()).unwrap();
                    q.x += q.vx * time;
                    q.y += q.vy * time;
                    vec![q]
                });
            let calls = Cell::new(0);
            let mut near = |p, r, out: &mut ObstacleBuffer| {
                let n = calls.get();
                calls.set(n + 1);
                let q = &row["near"][n];
                compare(
                    &json!(p),
                    &q["point"],
                    &format!("{label} frame{frame} near point"),
                );
                compare(&json!(r), &q["radius"], "near radius");
                for o in &obstacles {
                    out.push(*o)?;
                }
                Ok(())
            };
            let signals = Cell::new(0);
            let mut query = |route: &Route, front, speed| {
                let n = signals.get();
                signals.set(n + 1);
                let q = &row["signals"][n];
                compare(&json!(front), &q["front"], "signal front");
                compare(&json!(speed), &q["speed"], "signal speed");
                compare(&json!(route.head().serial()), &q["head"], "signal head");
                compare(&json!(route.station()), &q["s"], "signal station");
                Ok(SignalAhead {
                    distance: q["distance"].as_f64().unwrap_or(f64::INFINITY),
                    held: q["held"].as_bool().unwrap(),
                })
            };
            let mut inputs = ControllerInputs {
                near: &mut near,
                parked_cars:None, external_cars: &external,
                emergencies: &emergency,
                signals: if d["signals"] == true {
                    SignalProvider::Query(&mut query)
                } else {
                    SignalProvider::Absent
                },
            };
            let events = traffic
                .update(&g, dt, &mut inputs, &mut rng)
                .unwrap()
                .iter()
                .map(|e| match e {
                    TrafficEvent::Honk { actor, long } => {
                        json!({"kind":"honk","key":actor.encoded(),"long":long})
                    }
                    TrafficEvent::Retired { actor } => {
                        json!({"kind":"retired","key":actor.encoded()})
                    }
                })
                .collect::<Vec<_>>();
            compare(
                &json!(events),
                &row["events"],
                &format!("{label} frame{frame} events"),
            );
            assert_eq!(calls.get(), row["near"].as_array().unwrap().len());
            assert_eq!(signals.get(), row["signals"].as_array().unwrap().len());
            assert_eq!(
                draws.get(),
                row["draws"].as_u64().unwrap() as usize,
                "{label} frame{frame} RNG"
            );
            if row["state"].is_array() {
                compare(
                    &json!(traffic.agents.iter().map(snapshot).collect::<Vec<_>>()),
                    &row["state"],
                    &format!("{label} frame{frame}"),
                );
            }
        }
    }
}
#[test]
fn controller_preparation_input_caps_errors_and_tracking_are_explicit_and_budgeted() {
    let mut g = DriveGraph::default();
    let _receipt=g.add_batch(serde_json::from_value(json!([{"id":"a","u":"a","v":"b","pts":[[0.,0.],[100.,0.]],"hw":"residential","width":9,"oneway":true}])).unwrap()).unwrap();
    let budget = g.budget().clone();
    let graph_bytes = budget.usage().bytes;
    let ids = CityIds::new(&budget, 1).unwrap();
    let mut traffic = Traffic::new(&g, ids, TrafficLimits::default()).unwrap();
    let s = SpawnSampler::new(&g, g.edges().to_vec(), SpawnKind::Explicit("hatch".into())).unwrap();
    assert!(matches!(
        traffic
            .spawn(&g, &s, &mut || 0.5, &mut |_, _, _| true, &mut |_| true)
            .unwrap(),
        SpawnOutcome::Spawned(_)
    ));
    drop(s);
    let before = budget.usage().bytes;
    assert!(
        traffic
            .prepare_controller(
                &g,
                ControllerLimits {
                    bytes: 1,
                    ..ControllerLimits::default()
                }
            )
            .is_err()
    );
    assert_eq!(budget.usage().bytes, before);
    let called = Cell::new(0);
    let mut near = |_, _, _: &mut ObstacleBuffer| {
        called.set(called.get() + 1);
        Ok(())
    };
    let mut inputs = ControllerInputs {
        near: &mut near,
        parked_cars:None, external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    assert!(
        traffic
            .update(&g, 1. / 60., &mut inputs, &mut || 0.5)
            .is_err()
    );
    assert_eq!(called.get(), 0);
    traffic
        .prepare_controller(
            &g,
            ControllerLimits {
                obstacles: 0,
                ..ControllerLimits::default()
            },
        )
        .unwrap();
    assert!(
        traffic
            .prepare_controller(&g, ControllerLimits::default())
            .is_err()
    );
    // Real Route/Scratch, with the historical full65536 semantic bound. Empty
    // backing arrays no longer consume11MiB; refusal precedes any allocation.
    let unchanged=snapshot(&traffic.agents[0]);
    let work=traffic.controller.as_mut().unwrap();
    assert_eq!(work.limits.lane_pieces,65_536);assert_eq!(work.lane_bytes,0);
    assert_eq!((work.lane.capacity(),work.pieces.capacity()),(0,0));
    let before=budget.usage().bytes;
    let blocker=budget.reserve_memory(budget.limits().bytes-before).unwrap();
    assert!(prepare_lane(&traffic.agents[0],12.,work).is_err());
    assert_eq!((work.lane.capacity(),work.pieces.capacity(),work.lane_bytes),(0,0,0));
    assert_eq!(budget.usage().bytes,budget.limits().bytes);drop(blocker);
    compare(&snapshot(&traffic.agents[0]),&unchanged,"lane credit refusal before this agent movement/events");
    let mut original=Vec::new();let agent=&traffic.agents[0];
    let count=agent.route.ahead(agent.vehicle.car.dimensions().length/2.+3.,16.,&mut original).unwrap();
    assert_eq!(prepare_lane(agent,12.,work).unwrap()[0],count as f64);
    assert_eq!(work.lane[..count*5].iter().map(|v|v.to_bits()).collect::<Vec<_>>(),original[..count*5].iter().map(|v|v.to_bits()).collect::<Vec<_>>());
    assert_eq!(work.lane_bytes,work.lane.capacity()*8+work.pieces.capacity()*std::mem::size_of::<[f64;6]>());
    assert!(work.lane_bytes<65_536*LANE_PIECE_GROWTH_BYTES);
    let warm=(budget.usage().bytes,work.lane.capacity(),work.pieces.capacity());
    prepare_lane(agent,12.,work).unwrap();assert_eq!((budget.usage().bytes,work.lane.capacity(),work.pieces.capacity()),warm);
    let state = snapshot(&traffic.agents[0]);
    let mut over = |_, _, out: &mut ObstacleBuffer| {
        out.push(Obstacle {
            x: 0.,
            y: 0.,
            z: None,
            r: 1.,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Player,
            car_key: None,
            piece_key: None,
        })
    };
    let mut inputs = ControllerInputs {
        near: &mut over,
        parked_cars:None, external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    assert!(
        traffic
            .update(&g, 1. / 60., &mut inputs, &mut || panic!(
                "no RNG before validated obstacles"
            ))
            .is_err()
    );
    compare(
        &snapshot(&traffic.agents[0]),
        &state,
        "input cap before actor movement",
    );
    let mut empty = |_, _, _: &mut ObstacleBuffer| Ok(());
    let invalid = ExternalCar {
        key: CarKey(1),
        mode: CarMode::Other,
        h: 0.,
        length: 4.,
        working: false,
        bin_round: false,
    };
    let mut inputs = ControllerInputs {
        near: &mut empty,
        parked_cars:None, external_cars: &[invalid],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    assert!(
        traffic
            .update(&g, 1. / 60., &mut inputs, &mut || 0.5)
            .is_err()
    );
    struct Flat(bool);
    impl crate::play::Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            7.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            self.0
        }
    }
    assert!(traffic.track_support(&Flat(false)).is_err());
    assert!(traffic.agents[0].vehicle.support.height.is_none());
    traffic.track_support(&Flat(true)).unwrap();
    assert_eq!(traffic.agents[0].vehicle.support.height, Some(7.));
    // R151 reached the first Source controller with empty passing maps but
    // only10,499B spare. Empty maps have no backing allocation to reserve.
    let controller=&mut traffic.agents[0].controller;
    assert!(controller.sides.is_empty());assert!(controller._allocation.is_none());
    let empty_bytes=budget.usage().bytes;
    for key in 0..3{controller.remember_side(&budget,PassKey::Piece(key),key%2==0,256).unwrap();}
    let first_bytes=budget.usage().bytes;
    assert!(first_bytes-empty_bytes<10_499);
    let capacity=controller.sides.capacity();let sides=std::array::from_fn::<_,3,_>(|n|controller.sides.get(&PassKey::Piece(n as u64)).copied());
    let hold=budget.reserve_memory(budget.limits().bytes-first_bytes).unwrap();
    let held_bytes=budget.usage().bytes;
    assert!(controller.remember_side(&budget,PassKey::Piece(3),false,256).is_err());
    assert_eq!(std::array::from_fn::<_,3,_>(|n|controller.sides.get(&PassKey::Piece(n as u64)).copied()),sides);assert_eq!(controller.sides.len(),3);assert_eq!(controller.sides.capacity(),capacity);
    assert_eq!(budget.usage().bytes,held_bytes,"failed growth refunds the delta and changes no choice");
    drop(hold);
    for key in 3..256{controller.remember_side(&budget,PassKey::Piece(key),key%2==0,256).unwrap();}
    let all_bytes=budget.usage().bytes;
    assert_eq!(controller.sides.len(),256);
    assert!(all_bytes-empty_bytes<256*96+256,"actual complete map replaces unused maximum-room allowance");
    assert!(controller.remember_side(&budget,PassKey::Piece(256),true,256).is_err());
    assert_eq!(controller.sides.len(),256);assert_eq!(budget.usage().bytes,all_bytes);
    controller.sides.retain(|key,_|matches!(key,PassKey::Piece(n)if *n<3));
    for key in 256..300{controller.remember_side(&budget,PassKey::Piece(key),false,256).unwrap();}
    assert_eq!(controller.sides.len(),47,"real retained backing storage remains paid after removals/rehash");
    drop(traffic);
    assert_eq!(budget.usage().bytes, graph_bytes);
}

#[test]
fn external_mover_keeps_real_body_and_lease_while_source_ai_advances_once(){
    let fixture:Value=serde_json::from_slice(include_bytes!("../../../../../tests/fixtures/traffic-controller.json")).unwrap();
    let c=&fixture["cases"][0];let d=&c["definition"];
    let mut g=DriveGraph::default();let _batch=g.add_batch(serde_json::from_value(d["roads"].clone()).unwrap()).unwrap();
    let ids=CityIds::new(g.budget(),1024).unwrap();let mut t=Traffic::new(&g,ids.clone(),TrafficLimits::default()).unwrap();
    let mut n=0;let mut r=||{let v=c["random"][n].as_f64().unwrap_or(0.5);n+=1;v};
    for a in d["agents"].as_array().unwrap(){seed_agent(&mut t,&g,a,&mut r);}
    t.prepare_controller(&g,ControllerLimits::default()).unwrap();
    let id=t.agents[0].vehicle.id();let car=&mut t.agents[0].vehicle.car;
    car.external_motion=Some(crate::driving::ExternalMotion{wheel_count:4,owner:3,sequence:9,linear_velocity:[car.vx,car.vy,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});
    let before=(car.x,car.y,car.h,car.vx,car.vy,car.w,car.external_motion);
    t.agents[0].controller.heard=Some(2.);
    let mut near=|_,_,_:&mut ObstacleBuffer|Ok(());
    let mut inputs=ControllerInputs{near:&mut near,parked_cars:None, external_cars:&[],emergencies:&[],signals:SignalProvider::Absent};
    t.update_guarded_with_external(&g,1./60.,&mut inputs,&mut r,&mut |_|true,&mut |a|a.vehicle.id()==id).unwrap();
    let a=&t.agents[0];let car=&a.vehicle.car;
    assert_eq!((car.x,car.y,car.h,car.vx,car.vy,car.w,car.external_motion),before);
    assert!((a.controller.heard.unwrap()-(2.-0.5/60.)).abs()<1e-12);
    let intent=a.motion_intent();assert!(intent.target.into_iter().chain([intent.speed,intent.heading]).all(f64::is_finite));assert!(ids.is_live(id));
    assert!(t.update_guarded(&g,1./60.,&mut inputs,&mut r,&mut |_|true).is_err(),"legacy wrapper cannot silently advance an external body");
}
