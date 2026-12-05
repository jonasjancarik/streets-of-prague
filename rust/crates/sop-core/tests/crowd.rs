use serde_json::{Value, json};
use sop_core::{
    city_identity::CityIds,
    crowd::*,
    network::{GraphBudget, GraphLimits, RawStreetEdge, WalkGraph},
};
use std::cell::Cell;
struct Env<'a> {
    def: &'a Value,
    obstacles: &'a Value,
}
impl Environment for Env<'_> {
    fn cell(&self, x: f64, y: f64) -> Result<u8, Error> {
        Ok(
            if self.def["wall"] == true && x > 6. && x < 7. && y > -0.8 {
                255
            } else {
                0
            },
        )
    }
    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
        Ok(false)
    }
    fn road(&self, _: f64, y: f64) -> Result<Option<bool>, Error> {
        Ok((self.def["road"] == true).then_some(y.abs() < 3.))
    }
    fn obstacles(
        &self,
        _: f64,
        _: f64,
        _: f64,
        visit: &mut dyn FnMut(Obstruction),
    ) -> Result<(), Error> {
        if let Some(list) = self.obstacles.as_array() {
            for o in list {
                visit(Obstruction {
                    x: o["x"].as_f64().unwrap(),
                    y: o["y"].as_f64().unwrap(),
                    height: o["z"].as_f64(),
                    radius: o["r"].as_f64().unwrap(),
                    vx: o["vx"].as_f64().unwrap(),
                    vy: o["vy"].as_f64().unwrap(),
                    kind: ObstructionKind::Car,
                });
            }
        }
        Ok(())
    }
}
fn snapshot(p: &Person) -> Value {
    json!({"edge":p.edge.raw().id,"station":p.station,"forward":p.forward,"side":p.side,"lane":p.lane,"speed":p.speed,"x":p.x,"y":p.y,"heading":p.heading,"vx":p.vx,"vy":p.vy,"state":p.state,"time":p.time,"pause":p.pause,"z":p.z,"dodge":p.dodge,"dodge_to":p.dodge_to,"pace":p.pace,"cap":p.cap,"stuck":p.stuck,"serial":p.serial,"animation":p.animation,"look":{"shirt":format!("#{:06x}",p.appearance.look.hex[0]),"trousers":format!("#{:06x}",p.appearance.look.hex[1]),"skin":format!("#{:06x}",p.appearance.look.hex[2]),"hair":format!("#{:06x}",p.appearance.look.hex[3]),"sleeves":p.appearance.look.sleeves}})
}
fn compare(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
            "{path}: {a} != {b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (k, v) in a {
                compare(v, &b[k], &format!("{path}.{k}"))
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}
#[test]
fn actual_crowd_source_walk_avoid_sides_turn_flee_and_rejoin() {
    let fixture: Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["definition"]["name"].as_str().unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 8).unwrap();
        let mut graph = WalkGraph::with_budget(budget.clone());
        let raw: Vec<RawStreetEdge> =
            serde_json::from_value(case["definition"]["edges"].clone()).unwrap();
        let receipt = graph.add_batch(raw).unwrap();
        let count = case["spots"].as_array().unwrap().len();
        let mut crowd = Crowd::new(
            &graph,
            Limits {
                people: count,
                ..Default::default()
            },
        )
        .unwrap();
        let random = case["random"].as_array().unwrap();
        let draws = Cell::new(0usize);
        let mut rng = || {
            let i = draws.get();
            draws.set(i + 1);
            random[i].as_f64().unwrap()
        };
        let env = Env {
            def: &case["definition"],
            obstacles: &Value::Null,
        };
        if let Some(v) = case["definition"]["nearest"].as_array() {
            let found = crowd
                .nearest(&env, v[0].as_f64().unwrap(), v[1].as_f64().unwrap())
                .unwrap()
                .unwrap();
            assert_eq!(found.edge.raw().id, case["spots"][0]["edge"]);
            assert!((found.station - case["spots"][0]["station"].as_f64().unwrap()).abs() < 1e-8);
        }
        for (i, spot) in case["spots"].as_array().unwrap().iter().enumerate() {
            crowd
                .prepare_at(
                    &graph,
                    &env,
                    Spot {
                        edge: graph.get(spot["edge"].as_str().unwrap()).unwrap().clone(),
                        station: spot["station"].as_f64().unwrap(),
                    },
                    Wardrobe {
                        cold: 0.2,
                        warm: 0.4,
                    },
                    &mut rng,
                )
                .unwrap();
            compare(
                &snapshot(crowd.pending().unwrap()),
                &case["initial"][i],
                name,
            );
            let before = draws.get();
            assert_eq!(crowd.admit(&ids, &mut |_| false).unwrap(), None);
            assert_eq!(draws.get(), before);
            assert_eq!(ids.available(), 8 - i);
            crowd.admit(&ids, &mut |_| true).unwrap();
            crowd.people_mut()[i].support_mut().height = Some(0.);
        }
        let mut stable: Vec<_> = crowd.people().iter().map(|p| p.id()).collect();
        for (frame, expected) in case["frames"].as_array().unwrap().iter().enumerate() {
            let env = Env {
                def: &case["definition"],
                obstacles: &expected["obstacles"],
            };
            let threats = expected["threats"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| Threat {
                    x: t["x"].as_f64().unwrap(),
                    y: t["y"].as_f64().unwrap(),
                    vx: t["vx"].as_f64().unwrap(),
                    vy: t["vy"].as_f64().unwrap(),
                })
                .collect::<Vec<_>>();
            crowd
                .update(
                    &graph,
                    &env,
                    1. / 60.,
                    &threats,
                    None,
                    1.,
                    &mut rng,
                    &mut |_| true,
                    &mut |_, _| true,
                )
                .unwrap();
            assert_eq!(
                draws.get(),
                expected["draws"].as_u64().unwrap() as usize,
                "{name} frame {frame} RNG"
            );
            for (i, p) in crowd.people().iter().enumerate() {
                compare(
                    &snapshot(p.person()),
                    &expected["people"][i],
                    &format!("{name} frame {frame} person {i}"),
                );
                assert_eq!(p.id(), stable[i]);
            }
        }
        graph.release(receipt).unwrap();
        crowd.sync_graph(&graph).unwrap();
        assert!(crowd.people().iter().all(|p| p.person().edge.refs() == 0));
        // Arc-owned retired edges and IDs remain retained until actual owner drop.
        assert!(budget.usage().bytes > 0);
        for id in stable.drain(..) {
            assert!(ids.is_live(id))
        }
        drop(crowd);
        drop(graph);
        drop(ids);
        assert_eq!(budget.usage().bytes, 0);
    }
}
#[test]
fn horn_source_scare_uses_same_people_order_three_draws_and_no_level_filter() {
    let budget=GraphBudget::new(GraphLimits::default());
    let ids=CityIds::new(&budget,4).unwrap();
    let mut graph=WalkGraph::with_budget(budget);
    let _batch=graph.add_batch(serde_json::from_value(json!([
        {"id":"a","u":"0","v":"1","hw":"footway","width":4,"pts":[[0,0],[40,0]]}
    ])).unwrap()).unwrap();
    let env=Env{def:&Value::Null,obstacles:&Value::Null};
    let mut crowd=Crowd::new(&graph,Limits{people:4,..Default::default()}).unwrap();
    for station in [2.,8.,25.,35.] {
        crowd.prepare_at(&graph,&env,Spot{edge:graph.edges()[0].clone(),station},Wardrobe::default(),&mut||0.7).unwrap();
        crowd.admit(&ids,&mut |_|true).unwrap();
    }
    crowd.people_mut()[0].support_mut().level=Some(1);
    let first=crowd.people()[0].id();let down=crowd.people()[1].id();
    crowd.knock(down,[0.,0.],0,&mut||0.5).unwrap();
    let unchanged:Vec<_>=crowd.people().iter().skip(1).map(|p|snapshot(p.person())).collect();
    let before=crowd.people()[0].person().clone();let mut draws=0;
    assert_eq!(crowd.source_scare_count([5.,0.],8.,&mut||{draws+=1;0.5}).unwrap(),1);
    assert_eq!(draws,3);assert_eq!(crowd.people()[0].id(),first);
    let p=crowd.people()[0].person();assert_eq!(p.state,State::Flee);assert_eq!(p.support.level,Some(1));
    assert_eq!([p.x,p.y,p.heading],[before.x,before.y,before.heading]);assert_eq!(p.time,3.5);
    let angle=before.y.atan2(before.x-5.);assert!((p.vx-angle.cos()*5.5).abs()<1e-12);assert!((p.vy-angle.sin()*5.5).abs()<1e-12);
    assert_eq!(crowd.people().iter().skip(1).map(|p|snapshot(p.person())).collect::<Vec<_>>(),unchanged);
    assert_eq!(crowd.source_scare_count([5.,0.],8.,&mut||panic!("a fleeing/down/outside person must not draw")).unwrap(),0);
}
#[test]
fn readiness_holds_one_lease_while_neighbor_walks_and_callback_failure_is_fatal() {
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new(&budget, 2).unwrap();
    let mut graph = WalkGraph::with_budget(budget.clone());
    let receipt = graph
        .add_batch(
            serde_json::from_value(
                json!([{"id":"a","u":"0","v":"1","hw":"footway","width":4,"pts":[[0,0],[20,0]]}]),
            )
            .unwrap(),
        )
        .unwrap();
    let env = Env {
        def: &Value::Null,
        obstacles: &Value::Null,
    };
    let mut crowd = Crowd::new(
        &graph,
        Limits {
            people: 2,
            ..Default::default()
        },
    )
    .unwrap();
    for station in [2., 8.] {
        crowd
            .prepare_at(
                &graph,
                &env,
                Spot {
                    edge: graph.edges()[0].clone(),
                    station,
                },
                Wardrobe::default(),
                &mut || 0.7,
            )
            .unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap();
    }
    let id = crowd.people()[0].id();
    let held = snapshot(crowd.people()[0].person());
    let before = crowd.people()[1].person().x;
    for _ in 0..60 {
        crowd
            .update(
                &graph,
                &env,
                1. / 60.,
                &[],
                None,
                1.,
                &mut || 0.7,
                &mut |p| p.id() != id,
                &mut |_, _| true,
            )
            .unwrap();
    }
    assert_eq!(snapshot(crowd.people()[0].person()), held);
    assert!(crowd.people()[1].person().x > before);
    crowd
        .update(
            &graph,
            &env,
            1. / 60.,
            &[],
            None,
            1.,
            &mut || 0.7,
            &mut |_| true,
            &mut |_, _| true,
        )
        .unwrap();
    assert_ne!(snapshot(crowd.people()[0].person()), held);
    assert!(ids.is_live(id));
    struct Missing(Cell<usize>);
    impl Environment for Missing {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            self.0.set(self.0.get() + 1);
            Err(Error::Invalid("missing test data"))
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            panic!("no callback after fault")
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            panic!("no callback after fault")
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            panic!("no callback after fault")
        }
    }
    let missing = Missing(Cell::new(0));
    assert!(
        crowd
            .update(
                &graph,
                &missing,
                1. / 60.,
                &[],
                None,
                1.,
                &mut || 0.7,
                &mut |_| true,
                &mut |_, _| true
            )
            .is_err()
    );
    assert_eq!(missing.0.get(), 1);
    assert!(
        crowd
            .update(
                &graph,
                &env,
                1. / 60.,
                &[],
                None,
                1.,
                &mut || panic!("no retry random"),
                &mut |_| true,
                &mut |_, _| true
            )
            .is_err()
    );
    assert!(ids.is_live(id));
    graph.release(receipt).unwrap();
    drop(crowd);
    drop(graph);
    drop(ids);
    assert_eq!(budget.usage().bytes, 0);
}

fn ejection_snapshot(p: &Person) -> Value {
    let mut v = snapshot(p);
    v["then"] = json!(p.then);
    v["hurt"] = json!(p.hurt);
    v["grave"] = json!(p.grave);
    v["seed"] = json!(p.rider_seed);
    v
}
#[test]
fn actual_spawn_at_inherits_rider_and_down_hurt_then_recovery() {
    use sop_core::driving::cycle::RiderLook;
    let f: Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/crowd-ejection.json"
    ))
    .unwrap();
    for case in f["cases"].as_array().unwrap() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 8).unwrap();
        let mut graph = WalkGraph::with_budget(budget);
        let _batch = graph
            .add_batch(serde_json::from_value(f["edges"].clone()).unwrap())
            .unwrap();
        let mut c = Crowd::new(
            &graph,
            Limits {
                people: 8,
                ..Default::default()
            },
        )
        .unwrap();
        let env = Env {
            def: &Value::Null,
            obstacles: &Value::Null,
        };
        let draws = Cell::new(0);
        let mut r = || {
            let i = draws.get();
            draws.set(i + 1);
            case["random"][i].as_f64().unwrap()
        };
        let d = &case["definition"];
        let point = [
            d["point"][0].as_f64().unwrap(),
            d["point"][1].as_f64().unwrap(),
        ];
        let rider = RiderLook {
            look: Look {
                hex: [0xd70f64, 0x23272e, 0xe3b99a, 0x2a1d15],
                sleeves: true,
            },
            seed: d["seed"].as_u64(),
        };
        let w = Wardrobe {
            cold: 0.2,
            warm: 0.4,
        };
        c.prepare_spawn_at(&graph, &env, point, Some(rider), w, &mut r)
            .unwrap();
        compare(
            &ejection_snapshot(c.pending().unwrap()),
            &case["initial"],
            "source spawnAt",
        );
        assert_eq!(draws.get(), case["spawnDraws"].as_u64().unwrap() as usize);
        assert_eq!(
            c.pending().unwrap().appearance.choice,
            rider.seed.map_or(9, |s| (s % 14) as usize)
        );
        assert!(c.admit(&ids, &mut |_| false).unwrap().is_none());
        let before = draws.get();
        c.prepare_spawn_at(&graph, &env, point, Some(rider), w, &mut r)
            .unwrap();
        assert_eq!(draws.get(), before);
        assert_eq!(ids.available(), 8);
        assert!(
            c.prepare_spawn_at(
                &graph,
                &env,
                [point[0] + 1., point[1]],
                Some(rider),
                w,
                &mut r
            )
            .is_err()
        );
        assert_eq!(draws.get(), before);
        let id = c.admit(&ids, &mut |_| true).unwrap().unwrap();
        c.knock(id, [4., 2.], d["hurt"].as_u64().unwrap() as u8, &mut r)
            .unwrap();
        c.run_after_getup(id, [0., 5.]).unwrap();
        compare(
            &ejection_snapshot(c.people()[0].person()),
            &case["knocked"],
            "source knock",
        );
        assert_eq!(draws.get(), case["knockDraws"].as_u64().unwrap() as usize);
        let mut next = 0;
        let samples = case["frames"].as_array().unwrap();
        for step in 0..case["steps"].as_u64().unwrap() {
            let seen = step % 7 != 0;
            c.update(
                &graph,
                &env,
                0.1,
                &[],
                None,
                1.,
                &mut r,
                &mut |_| true,
                &mut |_, _| seen,
            )
            .unwrap();
            if next < samples.len() && samples[next]["step"].as_u64().unwrap() == step + 1 {
                let expected = &samples[next];
                compare(
                    &ejection_snapshot(c.people()[0].person()),
                    &expected["state"],
                    &format!("down source step{}", step + 1),
                );
                assert_eq!(draws.get(), expected["draws"].as_u64().unwrap() as usize);
                next += 1;
            }
        }
        assert_eq!(next, samples.len());
        c.revive(id).unwrap();
        compare(
            &ejection_snapshot(c.people()[0].person()),
            &case["revived"],
            "source revive",
        );
        assert!(c.retire(id));
        assert_eq!(ids.available(), 8);
    }
}
#[test]
fn full_source_constructor_scatter_and_same_id_place_preserve_actual_choices() {
    let fixture: Value = serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
    let case = &fixture["cases"][0];
    let budget = GraphBudget::new(GraphLimits::default());
    let ids = CityIds::new_with_crowd_pool(&budget, 1024, 2416).unwrap();
    let people_ids = ids.crowd_pool().unwrap();
    let mut graph = WalkGraph::with_budget(budget.clone());
    let _batch = graph.add_batch(serde_json::from_value(case["definition"]["edges"].clone()).unwrap()).unwrap();
    let empty = json!([]);
    let env = Env { def: &case["definition"], obstacles: &empty };
    let mut crowd = Crowd::new(&graph, Limits { people: 2416, ..Default::default() }).unwrap();
    // The other authenticated graph edges model metadata-only neighbours.
    // This constructor's actual loaded World owns only the first edge.
    let topology = PopulationTopology::prepare(&graph, &graph.edges()[..1]).unwrap();
    let draws = Cell::new(0usize);
    let mut rng = || { draws.set(draws.get() + 1); 0.4 };
    for serial in 0..2400 {
        let mut c = crowd.begin_population_constructor_with_topology(&graph, &topology).unwrap();
        let before = draws.get();
        assert!(matches!(crowd.advance_spawn_at_cursor(&mut c, &env, Wardrobe::default(), &mut rng, &mut |_|false).unwrap(), SpawnProgress::Support(_)));
        let chosen = draws.get();
        assert!(chosen > before);
        assert!(matches!(crowd.advance_spawn_at_cursor(&mut c, &env, Wardrobe::default(), &mut rng, &mut |_|false).unwrap(), SpawnProgress::Support(_)));
        assert_eq!(draws.get(), chosen, "held Source choice cannot reroll");
        assert!(matches!(crowd.advance_spawn_at_cursor(&mut c, &env, Wardrobe::default(), &mut rng, &mut |_|true).unwrap(), SpawnProgress::Ready));
        assert_eq!(crowd.pending().unwrap().serial, serial);
        assert!(std::sync::Arc::ptr_eq(&crowd.pending().unwrap().edge, &graph.edges()[0]));
        let id = crowd.admit(&people_ids, &mut |_|true).unwrap().unwrap();
        assert!(id.slot() >= 1024);
    }
    assert_eq!((crowd.people().len(), ids.active(), people_ids.active()), (2400, 0, 2400));
    let mut pass = population::Pass::new(&graph, &crowd,
        population::Sampler::new(&graph, graph.edges(), |e| Ok(e.path().length())).unwrap(),
        1200, false, [0.; 2]).unwrap();
    let mut retired = 0;
    let mut moved = 0;
    loop {
        match pass.next(&crowd, &mut rng, &mut |_|true, &|_|false).unwrap() {
            population::Action::Retire(id) => { assert!(crowd.retire(id)); retired += 1; }
            population::Action::Relocate(id, spot) => {
                let a = crowd.people().iter().find(|p|p.id()==id).unwrap().person();
                let (serial, look) = (a.serial, a.appearance);
                let mut c = crowd.begin_population_relocate(&graph, id, spot).unwrap();
                assert!(matches!(crowd.advance_spawn_at_cursor(&mut c, &env, Wardrobe::default(), &mut rng, &mut |_|true).unwrap(), SpawnProgress::Ready));
                let p = crowd.people().iter().find(|p|p.id()==id).unwrap().person();
                assert_eq!((p.serial, p.appearance), (serial, look));
                moved += 1;
            }
            population::Action::Add(_) => panic!("initial constructor room already has the exact wanted population"),
            population::Action::Complete => break,
        }
    }
    assert_eq!((retired, moved, crowd.people().len(), people_ids.active()), (1200, 1200, 1200, 1200));
    assert_eq!(ids.available(), 1024);
    eprintln!("Source constructor2400 -> initial scatter1200; same-ID places1200; Graph={} bytes; constructor draws={}", budget.usage().bytes, draws.get());
}
