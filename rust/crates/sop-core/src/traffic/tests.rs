use super::*;
use serde_json::{Value, json};
use std::cell::Cell;
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json")).unwrap()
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
fn graph(f: &Value) -> (DriveGraph, DriveBatch) {
    let mut g = DriveGraph::default();
    let b = g
        .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
        .unwrap();
    (g, b)
}
fn snapshot(a: &Agent) -> Value {
    let c = &a.vehicle.car;
    let support = &a.vehicle.support;
    let legs:Vec<_>=a.route.legs().iter().map(|l|json!({"edge":l.edge().map(|e|e.serial()),"s0":l.start(),"s1":l.end(),"turn":l.turn(),"speed":l.speed(),"path":l.path()})).collect();
    json!({"kind":c.class.body_key(),"variant":c.variant.as_ref().map(|v|&v.name),"paint":a.vehicle.paint(),"car":[c.x,c.y,c.h,c.vx,c.vy,c.w],"braking":c.braking,"support":{"hint":support.hint,"road_level":support.road_level,"grounded":support.grounded},"state":a.source_state(),"route":{"s":a.route.station(),"dead":a.route.dead(),"ended":a.route.ended(),"head":a.route.head().serial(),"legs":legs},"radius":a.vehicle.collision_radius(),"offsets":a.vehicle.collision_offsets().collect::<Vec<_>>()})
}
// This explicit branch-free fixture kernel is not a live update API. It follows
// actual Traffic.update with no obstacles/signals/emergency/kerb/action producers.
fn reference_free_flow(t: &mut Traffic, g: &DriveGraph, dt: f64, r: &mut dyn FnMut() -> f64) {
    let mut gone = vec![];
    for (i, a) in t.agents.iter_mut().enumerate() {
        let look = a.route.lookahead(6. + a.speed * 1.2);
        let target = (look.limit * a.cruise).min(a.vehicle.car.physical_spec.vmax * 0.75);
        a.notice = Some(match a.notice {
            Some(n) => n,
            None => 0.4 + sample(r).unwrap() * sample(r).unwrap() * 1.8,
        });
        a.stuck = (a.stuck - dt * 2.).max(0.);
        a.jam = 0.;
        a.ignore = (a.ignore - dt).max(0.);
        let acc = if target > a.speed { 3. } else { 9. };
        let c = &mut a.vehicle.car;
        c.braking = target < a.speed - 0.4 || (a.speed < 0.3 && target < 0.3);
        a.speed += (target - a.speed).clamp(-acc * dt, acc * dt);
        let p = a
            .route
            .advance(
                g,
                a.speed * dt,
                &mut RouteChoice {
                    random: r,
                    pick: None,
                },
            )
            .unwrap();
        if a.route.ended() {
            gone.push(i);
            continue;
        }
        let prev_x = c.x;
        let prev_y = c.y;
        c.x = p.x;
        c.y = p.y;
        let top = (a.speed * 0.5).clamp(0.3, 1.6);
        let wish = (-a.off * 1.5).clamp(-top, top);
        let v = a.off_v.unwrap_or(0.) + (wish - a.off_v.unwrap_or(0.)).clamp(-2.5 * dt, 2.5 * dt);
        a.off_v = Some(v);
        a.off += v * dt;
        let mut ang = p.ang;
        if a.off != 0. {
            c.x += p.ang.sin() * a.off;
            c.y -= p.ang.cos() * a.off;
            ang -= v.atan2(a.speed.max(1.5));
        }
        c.h += turn_of(c.h, ang) * (dt * 10.).min(1.);
        c.vx = (c.x - prev_x) / dt.max(1e-4);
        c.vy = (c.y - prev_y) / dt.max(1e-4);
        c.w = 0.;
        let on = a.route.legs()[0].edge();
        let next_leg = a.route.legs().get(1);
        let next = on.or_else(|| next_leg.and_then(|l| l.edge()));
        let named = next.and_then(|e| {
            level_on_lane(
                e,
                if on.is_some() {
                    a.route.station()
                } else {
                    next_leg.unwrap().start()
                },
            )
        });
        a.vehicle.support.road_level = if on.is_some() || named == a.vehicle.support.road_level {
            named
        } else {
            None
        };
        a.vehicle.support.grounded = next
            .is_some_and(|e| named.map_or(!e.raw().bridge && !e.raw().tunnel, |n| n == 0))
            && (on.is_some() || a.vehicle.support.grounded);
    }
    for i in gone.into_iter().rev() {
        t.agents.remove(i);
    }
}
#[test]
fn actual_source_spawn_constructor_refit_rng_and_branch_free_reference_motion() {
    let f = fixture();
    for (index, c) in f["cases"].as_array().unwrap().iter().enumerate() {
        let (g, _receipt) = graph(&f);
        let ids = CityIds::new(g.budget(), 1024).unwrap();
        let mut t = Traffic::new(&g, ids, TrafficLimits::default()).unwrap();
        let kind = if c["mode"] == "ordinary" {
            SpawnKind::Ordinary
        } else {
            SpawnKind::Explicit(c["kind"].as_str().unwrap().into())
        };
        let sampler = SpawnSampler::new(&g, vec![g.edges()[0].clone()], kind).unwrap();
        let draws = Cell::new(0);
        let mut rng = || {
            let k = draws.get();
            draws.set(k + 1);
            c["random"][k].as_f64().unwrap()
        };
        let avoid = Cell::new(0);
        let result = t
            .spawn(
                &g,
                &sampler,
                &mut rng,
                &mut |p, e, s| {
                    let k = avoid.get();
                    avoid.set(k + 1);
                    let q = &c["avoid"][k];
                    compare(&json!(p), &q["point"], "avoid point");
                    compare(&json!(e.serial()), &q["edge"], "avoid edge");
                    compare(&json!(s), &q["s"], "avoid s");
                    q["result"].as_bool().unwrap()
                },
                &mut |_| true,
            )
            .unwrap();
        assert!(matches!(result, SpawnOutcome::Spawned(_)));
        assert_eq!(draws.get(), c["spawnDraws"].as_u64().unwrap() as usize);
        assert_eq!(avoid.get(), c["avoid"].as_array().unwrap().len());
        compare(
            &snapshot(&t.agents[0]),
            &c["initial"],
            &format!("case{index} spawn"),
        );
        let mut last = 0;
        for expected in c["samples"].as_array().unwrap() {
            let step = expected["step"].as_u64().unwrap();
            for _ in last..step {
                reference_free_flow(&mut t, &g, c["dt"].as_f64().unwrap(), &mut rng);
            }
            last = step;
            compare(
                &t.agents.first().map_or(Value::Null, snapshot),
                &expected["state"],
                &format!("case{index} step{step}"),
            );
            assert_eq!(draws.get(), expected["draws"].as_u64().unwrap() as usize);
        }
        assert_eq!(draws.get(), c["random"].as_array().unwrap().len());
    }
}
#[test]
fn actual_source_all_type_admission_boundaries_spawn_weights_and_weekly_density() {
    let f = fixture();
    for b in f["boundaries"].as_array().unwrap() {
        let (g, _receipt) = graph(&f);
        let ids = CityIds::new(g.budget(), 1024).unwrap();
        let mut t = Traffic::new(&g, ids, TrafficLimits::default()).unwrap();
        if b["policy"] == "occupied" {
            let sampler = SpawnSampler::new(
                &g,
                vec![g.edges()[0].clone()],
                SpawnKind::Explicit("hatch".into()),
            )
            .unwrap();
            assert!(matches!(
                t.spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
                    true
                })
                .unwrap(),
                SpawnOutcome::Spawned(_)
            ));
        }
        let kind = b["kind"]
            .as_str()
            .map_or(SpawnKind::Ordinary, |k| SpawnKind::Explicit(k.into()));
        let edges = b["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| g.edges()[n.as_u64().unwrap() as usize - 1].clone())
            .collect();
        let sampler = SpawnSampler::new(&g, edges, kind).unwrap();
        let draws = Cell::new(0);
        let mut random = || {
            draws.set(draws.get() + 1);
            b["seed"].as_f64().unwrap()
        };
        let checks = Cell::new(0);
        let c = t
            .prepare_candidate(&g, &sampler, &mut random, &mut |p, e, s| {
                if b["avoid"].is_null() {
                    return true;
                }
                let k = checks.get();
                checks.set(k + 1);
                let q = &b["avoid"][k];
                compare(&json!(p), &q["point"], "boundary avoid point");
                compare(&json!(e.serial()), &q["edge"], "boundary avoid edge");
                compare(&json!(s), &q["s"], "boundary avoid s");
                q["result"].as_bool().unwrap()
            })
            .unwrap();
        let actual=c.map(|c|json!({"edge":c.edge.serial(),"s":c.station,"kind":c.kind,"ordinary":c.ordinary,"courier":c.courier}));
        compare(&json!(actual), &b["expected"], "spawn constructor boundary");
        assert_eq!(draws.get(), b["random"].as_array().unwrap().len());
        if let Some(avoid) = b["avoid"].as_array() {
            assert_eq!(checks.get(), avoid.len());
        }
    }
    for w in f["weights"].as_array().unwrap() {
        let (g, _receipt) = graph(&f);
        let kind = if w["ordinary"] == true {
            SpawnKind::Ordinary
        } else {
            SpawnKind::Explicit("hatch".into())
        };
        let s = SpawnSampler::new(&g, g.edges().to_vec(), kind).unwrap();
        compare(&json!(s.weights()), &w["weights"], "weights");
        compare(&json!(s.total()), &w["total"], "total");
        compare(
            &json!(
                s.pick(&mut || w["roll"].as_f64().unwrap())
                    .unwrap()
                    .unwrap()
                    .serial()
            ),
            &w["picked"],
            "pick",
        );
    }
    for time in f["times"].as_array().unwrap() {
        let t = time["t"].as_f64().unwrap();
        compare(&json!(road_load(t)), &time["load"], "road load");
        compare(&json!(traffic_wanted(t)), &time["wanted"], "wanted");
    }
    assert!(road_load(f64::NAN).is_none());
    assert!(traffic_wanted(-1.).is_none());
}
#[test]
fn missing_assets_and_capacity_preserve_pending_candidate_rng_id_and_density() {
    let f = fixture();
    let (g, _receipt) = graph(&f);
    let ids = CityIds::new(g.budget(), 1).unwrap();
    let mut t = Traffic::new(&g, ids.clone(), TrafficLimits::default()).unwrap();
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let draws = Cell::new(0);
    let mut rng = || {
        draws.set(draws.get() + 1);
        0.5
    };
    let candidate = t
        .prepare_candidate(&g, &sampler, &mut rng, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let before = draws.get();
    let SpawnOutcome::Blocked { candidate, gate } =
        t.admit(&g, candidate, &mut |_| false, &mut rng).unwrap()
    else {
        panic!("body gate")
    };
    assert_eq!(gate, AdmissionGate::BodyNotReady);
    assert_eq!(draws.get(), before);
    assert_eq!(ids.available(), 1);
    assert!(t.agents().is_empty());
    let SpawnOutcome::Spawned(id) = t.admit(&g, candidate, &mut |_| true, &mut rng).unwrap() else {
        panic!("resume same candidate")
    };
    assert_eq!(ids.available(), 0);
    assert!(ids.is_live(id));
    let vehicle = t.detach(id).unwrap();
    assert!(t.agents().is_empty());
    assert!(ids.is_live(id));
    assert!(!vehicle.support.grounded);
    assert!(vehicle.support.road_level.is_none());
    let candidate = t
        .prepare_candidate(&g, &sampler, &mut rng, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let before = draws.get();
    let SpawnOutcome::Blocked { candidate, gate } =
        t.admit(&g, candidate, &mut |_| true, &mut rng).unwrap()
    else {
        panic!("actor gate")
    };
    assert_eq!(gate, AdmissionGate::ActorCapacity);
    assert_eq!(draws.get(), before);
    drop(vehicle);
    assert!(!ids.is_live(id));
    let SpawnOutcome::Spawned(next) = t.admit(&g, candidate, &mut |_| true, &mut rng).unwrap()
    else {
        panic!("admit after transfer drop")
    };
    assert_ne!(next, id);
    let _transferred = t.detach(next).unwrap();
    let bike = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("bike".into()),
    )
    .unwrap();
    let candidate = t
        .prepare_candidate(&g, &bike, &mut rng, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let before = draws.get();
    let SpawnOutcome::Blocked { candidate, gate } = t
        .admit(
            &g,
            candidate,
            &mut |_| panic!("unsupported must not ask for hatch body"),
            &mut rng,
        )
        .unwrap()
    else {
        panic!("unsupported")
    };
    assert_eq!(gate, AdmissionGate::UnsupportedProfile);
    assert_eq!(candidate.kind(), "bike");
    assert_eq!(draws.get(), before);
    assert!(t.movement_gate().contains("not yet qualified"));
    let mut capped = Traffic::new(
        &g,
        ids.clone(),
        TrafficLimits {
            agents: 0,
            ..TrafficLimits::default()
        },
    )
    .unwrap();
    let candidate = capped
        .prepare_candidate(&g, &sampler, &mut rng, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let before = draws.get();
    assert!(matches!(
        capped
            .admit(
                &g,
                candidate,
                &mut |_| panic!("capacity precedes assets"),
                &mut rng
            )
            .unwrap(),
        SpawnOutcome::Blocked {
            gate: AdmissionGate::AgentCapacity,
            ..
        }
    ));
    assert_eq!(draws.get(), before);
    assert!(
        capped
            .prepare_candidate(&g, &sampler, &mut || f64::NAN, &mut |_, _, _| true)
            .is_err()
    );
}
#[test]
fn traffic_preparation_caps_foreign_handles_and_retained_ownership_release_budget() {
    let f = fixture();
    let (mut g, receipt) = graph(&f);
    let budget = g.budget().clone();
    let before = budget.usage().bytes;
    assert!(
        Traffic::new(
            &g,
            CityIds::new(&budget, 1).unwrap(),
            TrafficLimits {
                agents: usize::MAX,
                bytes: usize::MAX
            }
        )
        .is_err()
    );
    assert_eq!(budget.usage().bytes, before);
    let (foreign, _r) = graph(&f);
    assert!(SpawnSampler::new(&g, foreign.edges().to_vec(), SpawnKind::Ordinary).is_err());
    let ids = CityIds::new(&budget, 1).unwrap();
    let mut traffic = Traffic::new(&g, ids.clone(), TrafficLimits::default()).unwrap();
    let sampler = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("hatch".into()),
    )
    .unwrap();
    let SpawnOutcome::Spawned(id) = traffic
        .spawn(&g, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| {
            true
        })
        .unwrap()
    else {
        panic!("spawn")
    };
    drop(sampler);
    drop(g.release(receipt).unwrap());
    assert!(budget.usage().edges > 0);
    let vehicle = traffic.detach(id).unwrap();
    drop(traffic);
    assert_eq!(budget.usage().edges, 0);
    assert!(ids.is_live(id));
    assert!(budget.usage().bytes > 0);
    drop(vehicle);
    drop(ids);
    assert_eq!(budget.usage().bytes, 0);
}
