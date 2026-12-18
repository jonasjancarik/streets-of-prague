use super::*;
use serde_json::{Value, json};
use std::cell::Cell;
#[test]
fn explicit_source_police_preserves_blocked_candidate_paint_order_and_actual_armour() {
    for (roll,livery) in [(0.64,crate::police::Livery::Silver),(0.65,crate::police::Livery::City)] {
        let (g,_batch)=graph(&fixture());let ids=CityIds::new(g.budget(),1024).unwrap();
        let mut traffic=Traffic::new(&g,ids.clone(),TrafficLimits::default()).unwrap();
        let sampler=SpawnSampler::new(&g,vec![g.edges()[0].clone()],SpawnKind::Explicit("police".into())).unwrap();
        let candidate=traffic.prepare_candidate(&g,&sampler,&mut ||0.5,&mut |_,_,_|true).unwrap().unwrap();
        let SpawnOutcome::Blocked{candidate,gate}=traffic.admit(&g,candidate,&mut |_|true,&mut ||panic!("ordinary police gate precedes constructor" )).unwrap() else {panic!("ordinary gate")};
        assert_eq!(gate,AdmissionGate::BodySelectionUnavailable);
        let SpawnOutcome::Blocked{candidate,gate}=traffic.admit_police(&g,candidate,&mut ||false,&mut ||panic!("body readiness precedes constructor")).unwrap()else{panic!("resource gate")};
        assert_eq!(gate,AdmissionGate::BodyNotReady);assert_eq!(ids.available(),1024);
        let mut draws=0;let mut r=||{draws+=1;if draws==1{roll}else{0.5}};
        let SpawnOutcome::Spawned(id)=traffic.admit_police(&g,candidate,&mut ||true,&mut r).unwrap()else{panic!("actual source police")};
        assert!(draws>=2);let car=traffic.agents()[0].vehicle();
        assert_eq!(car.id(),id);assert_eq!(car.paint(),livery.paint());assert_eq!(car.police_body_key(),Some(crate::police::BodyKey{livery,ram:false}));
        assert!(!car.has_empty_cabin());let mut car=traffic.detach(id).unwrap();
        let shape=car.car.dimensions();let physical=car.car.physical.is_some();
        car.car.restore_dents(crate::damage::DentState::from_saved(Some(&[]),15,false).unwrap()).unwrap();
        let version=car.car.damage_state().unwrap().version();
        assert!(car.car.armour_police().unwrap());assert_eq!(car.car.damage_state().unwrap().broken(),12);
        assert_eq!(car.car.damage_state().unwrap().version(),version);assert_eq!(car.car.dimensions(),shape);assert_eq!(car.car.physical.is_some(),physical);
        assert!(!car.car.armour_police().unwrap());assert_eq!(car.police_body_key(),Some(crate::police::BodyKey{livery,ram:true}));
        assert!(!car.has_empty_cabin());
        let edge=g.edges()[0].clone();let station=project(edge.path(),car.car.x,car.car.y,0.,edge.path().length()).s;
        let pose=[car.car.x,car.car.y,car.car.h];let before=ids.available();
        traffic.adopt_police(&g,car,edge.clone(),station,&mut ||0.5).unwrap();
        assert_eq!(ids.available(),before);let returned=&traffic.agents()[0];assert_eq!(returned.vehicle.id(),id);
        assert_eq!([returned.vehicle.car.x,returned.vehicle.car.y,returned.vehicle.car.h],pose);assert_eq!(returned.speed,0.);
        assert_eq!(returned.kerb.unwrap().merge,8.);assert_eq!(returned.vehicle.police_body_key(),Some(crate::police::BodyKey{livery,ram:true}));
        let car=traffic.detach(id).unwrap();drop(car);assert!(!ids.is_live(id));
        let mut draws=0;let staged=PoliceConstructor::on_source_edge(&g,&edge,station,&mut ||{draws+=1;roll}).unwrap();
        assert_eq!(draws,1);assert_eq!(ids.available(),1024);assert_eq!(staged.car().world_samples().count(),12);
        assert_eq!(staged.car().four_wheel().unwrap().body_style,livery.style());drop(staged);
        // The real existing factory runs once, but no Agent is visible before
        // physical publication. Cancellation refunds its exact lease/Route.
        let before=g.budget().usage().bytes;let free=ids.available();
        let candidate=traffic.prepare_candidate(&g,&sampler,&mut ||0.5,&mut |_,_,_|true).unwrap().unwrap();
        let PoliceConstruction::Ready(staged)=traffic.stage_police(&g,candidate,&mut ||true,&mut ||roll).unwrap()else{panic!("actual staged patrol")};
        let id=staged.vehicle().id();assert!(ids.is_live(id));assert_eq!(ids.available(),free-1);assert!(traffic.agents().is_empty());assert!(staged.current(&traffic,&g));
        drop(staged);assert!(!ids.is_live(id));assert_eq!(ids.available(),free);assert_eq!(g.budget().usage().bytes,before);
        let candidate=traffic.prepare_candidate(&g,&sampler,&mut ||0.5,&mut |_,_,_|true).unwrap().unwrap();
        let PoliceConstruction::Ready(mut staged)=traffic.stage_police(&g,candidate,&mut ||true,&mut ||roll).unwrap()else{panic!("same factory")};
        let id=staged.vehicle().id();let pose=[staged.vehicle().car.x,staged.vehicle().car.y,staged.vehicle().car.h];
        staged.defer_first_physical_step();let published=traffic.publish_police(&g,staged).unwrap_or_else(|e|panic!("{:?}",e.error));
        assert_eq!(published,id);assert!(traffic.agents[0].police_birth_step);assert_eq!([traffic.agents[0].vehicle.car.x,traffic.agents[0].vehicle.car.y,traffic.agents[0].vehicle.car.h],pose);
        drop(traffic.detach(id).unwrap());assert_eq!(ids.available(),free);
    }
}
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
    json!({"kind":c.logical_key(),"variant":c.four_wheel().unwrap().variant.as_ref().map(|v|&v.name),"paint":a.vehicle.paint(),"car":[c.x,c.y,c.h,c.vx,c.vy,c.w],"braking":c.braking,"support":{"hint":support.hint,"road_level":support.road_level,"grounded":support.grounded},"state":a.source_state(),"route":{"s":a.route.station(),"dead":a.route.dead(),"ended":a.route.ended(),"head":a.route.head().serial(),"legs":legs},"radius":a.vehicle.collision_radius(),"offsets":a.vehicle.collision_offsets().collect::<Vec<_>>()})
}
// Explicit source branch-free fixture inputs; this calls the same production
// controller as multi-actor traces, with no native/default provider installed.
fn reference_free_flow(t: &mut Traffic, g: &DriveGraph, dt: f64, r: &mut dyn FnMut() -> f64) {
    if t.controller.is_none() {
        t.prepare_controller(g, ControllerLimits::default())
            .unwrap();
    }
    let mut near = |_, _, _: &mut ObstacleBuffer| Ok(());
    let mut inputs = ControllerInputs {
        near: &mut near,
        parked_cars:None, external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Absent,
    };
    t.update(g, dt, &mut inputs, r).unwrap();
}
#[test]
fn returning_physical_patrol_keeps_the_chase_readback_until_import() {
    struct Flat;
    impl crate::play::Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }
    let (graph, _batch) = graph(&fixture());
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    let edge = graph.edges()[0].clone();
    let sampler = SpawnSampler::new(&graph, vec![edge.clone()], SpawnKind::Explicit("police".into())).unwrap();
    let candidate = traffic.prepare_candidate(&graph, &sampler, &mut || 0.5, &mut |_,_,_| true).unwrap().unwrap();
    let SpawnOutcome::Spawned(id) = traffic.admit_police(&graph, candidate, &mut || true, &mut || 0.5).unwrap()
        else { panic!("patrol admission") };
    let mut car = traffic.detach(id).unwrap();
    let station = project(edge.path(), car.car.x, car.car.y, 0., edge.path().length()).s;
    let physical = crate::physical::Physics::new(&mut car.car, &Flat).unwrap();
    let before = physical.handoff(&car.car).unwrap();
    car.car.physical = Some(Box::new(physical));
    let pose = [car.car.x, car.car.y, car.car.h, car.car.vx, car.car.vy, car.car.w];
    traffic.adopt_police(&graph, car, edge, station, &mut || 0.5).unwrap();
    reference_free_flow(&mut traffic, &graph, 1. / 60., &mut || 0.5);
    let agent = &traffic.agents()[0];
    assert!(agent.vehicle.patrol_import_pending());
    assert_eq!(agent.vehicle.id(), id);
    assert_eq!(agent.route.station(), station);
    assert!(agent.motion_intent().speed > 0.);
    let c = &agent.vehicle.car;
    assert_eq!([c.x, c.y, c.h, c.vx, c.vy, c.w], pose);
    let after = c.physical.as_ref().unwrap().handoff(c).unwrap();
    assert_eq!(after.origin, before.origin);
    assert_eq!(after.axes, before.axes);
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
    let f: Value = serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic-admission.json")).unwrap();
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
    let police = SpawnSampler::new(
        &g,
        vec![g.edges()[0].clone()],
        SpawnKind::Explicit("police".into()),
    )
    .unwrap();
    let candidate = t
        .prepare_candidate(&g, &police, &mut rng, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let before = draws.get();
    assert!(matches!(
        t.admit(
            &g,
            candidate,
            &mut |_| panic!("police style not yet resolved"),
            &mut rng
        )
        .unwrap(),
        SpawnOutcome::Blocked {
            gate: AdmissionGate::BodySelectionUnavailable,
            ..
        }
    ));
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

#[test]
fn actual_two_wheel_constructor_retained_gate_rider_and_route_rng() {
    let f: Value = serde_json::from_slice(include_bytes!(
        "../../../../tests/fixtures/cycle_admission.json"
    ))
    .unwrap();
    for c in f["cases"].as_array().unwrap() {
        let (g, _batch) = graph(&f);
        let ids = CityIds::new(g.budget(), 8).unwrap();
        let mut t = Traffic::new(&g, ids.clone(), TrafficLimits::default()).unwrap();
        let sampler =
            SpawnSampler::new(&g, vec![g.edges()[0].clone()], SpawnKind::Ordinary).unwrap();
        let draws = Cell::new(0);
        let mut r = || {
            let i = draws.get();
            draws.set(i + 1);
            c["random"][i].as_f64().unwrap()
        };
        let candidate = t
            .prepare_candidate(&g, &sampler, &mut r, &mut |_, _, _| true)
            .unwrap()
            .unwrap();
        let boundary = draws.get();
        assert_eq!(candidate.kind(), c["kind"].as_str().unwrap());
        let old = t
            .admit(
                &g,
                candidate,
                &mut |_| panic!("legacy callback must not see cycles"),
                &mut r,
            )
            .unwrap();
        let SpawnOutcome::Blocked {
            candidate,
            gate: AdmissionGate::UnsupportedProfile,
        } = old
        else {
            panic!("legacy admission changed")
        };
        let w = crate::crowd::Wardrobe {
            cold: c["wardrobe"]["cold"].as_f64().unwrap(),
            warm: c["wardrobe"]["warm"].as_f64().unwrap(),
        };
        let mut need = None;
        let blocked = t
            .admit_vehicle(
                &g,
                candidate,
                &mut |n| {
                    need = Some(n);
                    false
                },
                &mut r,
                w,
            )
            .unwrap();
        let SpawnOutcome::Blocked {
            candidate,
            gate: AdmissionGate::BodyNotReady,
        } = blocked
        else {
            panic!("unready admission")
        };
        assert_eq!(draws.get(), boundary);
        assert_eq!(ids.available(), 8);
        assert_eq!(
            need.unwrap().courier.map(CourierColour::as_str),
            c["courier"].as_str()
        );
        let SpawnOutcome::Spawned(id) = t
            .admit_vehicle(&g, candidate, &mut |_| true, &mut r, w)
            .unwrap()
        else {
            panic!("ready admission")
        };
        assert_eq!(draws.get(), c["draws"].as_u64().unwrap() as usize);
        let a = &t.agents()[0];
        let car = &a.vehicle.car;
        assert!(car.four_wheel().is_none());
        assert!(car.physical.is_none());
        assert!(car.two_wheel().is_some());
        assert_eq!(a.vehicle.paint(), c["paint"].as_str().unwrap());
        assert_eq!(
            car.courier.map(crate::driving::cycle::bags::BagColour::as_str),
            c["courier"].as_str()
        );
        let look = car.rider.unwrap();
        for (i, k) in ["shirt", "trousers", "skin", "hair"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                look.hex[i],
                u32::from_str_radix(&c["rider"][k].as_str().unwrap()[1..], 16).unwrap()
            );
        }
        assert_eq!(look.sleeves, c["rider"]["sleeves"].as_bool().unwrap());
        compare(&json!([car.x, car.y, car.h]), &c["position"], "cycle pose");
        compare(&json!(a.speed()), &c["speed"], "cycle speed");
        compare(&json!(a.cruise()), &c["cruise"], "cycle cruise");
        let legs: Vec<_> = a
            .route
            .legs()
            .iter()
            .map(|l| json!({"edge":l.edge().map(|e|e.serial()),"s0":l.start(),"s1":l.end()}))
            .collect();
        compare(
            &json!({"s":a.route.station(),"head":a.route.head().serial(),"legs":legs}),
            &c["route"],
            "cycle Route",
        );
        let wire = serde_json::to_value(car).unwrap();
        let restored: Car = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(restored.rider, car.rider);
        assert_eq!(restored.courier, car.courier);
        let loose = t.detach(id).unwrap();
        assert_eq!(loose.id(), id);
        assert_eq!(ids.available(), 7);
        drop(loose);
        assert_eq!(ids.available(), 8);
    }
    for kind in [crate::two_wheel::Kind::Bike,crate::two_wheel::Kind::Moto]{
        let mut car=Car::from_two_wheel(kind,1.,2.,0.3).unwrap();
        car.courier=Some(crate::driving::cycle::bags::BagColour::Parcel);
        let wire=serde_json::to_value(&car).unwrap();assert_eq!(wire["courier"],json!("#f2a51a"));
        let restored:Car=serde_json::from_value(wire).unwrap();assert_eq!(restored.courier,car.courier);assert_eq!(restored.kind(),car.kind());
    }
    let c = Car::new(0., 0., 0.);
    let mut wire = serde_json::to_value(c).unwrap();
    assert!(wire.get("rider").is_none() && wire.get("courier").is_none());
    wire["courier"] = json!("#d70f64");
    assert!(serde_json::from_value::<Car>(wire).is_err());
}
