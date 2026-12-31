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
#[test]
fn long_segment_is_found_near_either_end_despite_nearby_short_paths() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"long","u":"a","v":"b","hw":"footway","width":3,"pts":[[-120,0],[120,0]]},
        {"id":"west","u":"c","v":"d","hw":"footway","width":3,"pts":[[-120,10],[-110,10]]},
        {"id":"east","u":"e","v":"f","hw":"footway","width":3,"pts":[[110,10],[120,10]]}
    ])).unwrap()).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let env = Env { def: &Value::Null, obstacles: &Value::Null };
    for x in [-117., 117.] {
        let hit = crowd.nearest(&env, x, 3.).unwrap().unwrap();
        assert_eq!(hit.edge.raw().id, "long");
        assert!((hit.station - (x + 120.)).abs() < 1e-8);
    }
}

#[test]
fn straight_street_keeps_the_same_pavement_in_both_recording_directions() {
    for reverse in [false, true] {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(json!([
            {"id":"in","u":"a","v":"b","hw":"residential","width":6,"pts":[[-40,0],[0,0]]},
            {"id":"out","u":if reverse {"c"} else {"b"},"v":if reverse {"b"} else {"c"},
             "hw":"residential","width":6,"pts":if reverse {[[40,0],[0,0]]} else {[[0,0],[40,0]]}}
        ])).unwrap()).unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let env = Env { def: &json!({"road":true}), obstacles: &Value::Null };
        let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
        let start = Spot { edge: graph.edges()[0].clone(), station: 36. };
        let y = crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap().y;
        crowd.admit(&ids, &mut |_| true).unwrap();
        for _ in 0..600 {
            crowd.update(&graph, &env, 1./60., &[], None, 1., &mut || 0.5,
                &mut |_| true, &mut |_, _| true).unwrap();
            assert!(crowd.people()[0].person().y * y.signum() >= 3.);
        }
        assert!(crowd.people()[0].person().x > 5.);
    }
}

#[test]
fn follower_waits_for_a_brief_pause_in_either_spawn_order() {
    for rear in [0, 1] {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(json!([
            {"id":"path","u":"a","v":"b","hw":"footway","width":1.6,"pts":[[-50,0],[50,0]]}
        ])).unwrap()).unwrap();
        let ids = CityIds::new(graph.budget(), 2).unwrap();
        let env = Env { def: &Value::Null, obstacles: &Value::Null };
        let mut crowd = Crowd::new(&graph, Limits { people: 2, ..Default::default() }).unwrap();
        for i in 0..2 {
            let station = if i == rear { 48. } else { 50. };
            let start = Spot { edge: graph.edges()[0].clone(), station };
            let mut draws = [0.8, 0.8, 0.].into_iter();
            crowd.prepare_at(&graph, &env, start, Wardrobe::default(),
                &mut || draws.next().unwrap_or(0.5)).unwrap();
            crowd.admit(&ids, &mut |_| true).unwrap();
        }
        // Only the leader takes a three-second pause on the first step.
        let mut draws = (if rear == 0 { [0.5, 0.] } else { [0., 0.5] }).into_iter();
        for frame in 0..600 {
            crowd.update(&graph, &env, 1./60., &[], None, 1.,
                &mut || draws.next().unwrap_or(0.5), &mut |_| true, &mut |_, _| true).unwrap();
            if frame == 0 { assert_eq!(crowd.people()[1-rear].person().pause, 3.); }
            assert!(crowd.people()[rear].person().forward);
        }
        assert!(crowd.people()[rear].person().x > 5.);
    }
}

#[test]
fn opposing_walkers_pass_on_the_right_on_a_narrow_path() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"path","u":"a","v":"b","hw":"footway","width":1.6,"pts":[[-20,0],[20,0]]}
    ])).unwrap()).unwrap();
    let ids = CityIds::new(graph.budget(), 2).unwrap();
    let env = Env { def: &Value::Null, obstacles: &Value::Null };
    let mut crowd = Crowd::new(&graph, Limits { people: 2, ..Default::default() }).unwrap();
    for (station, heading) in [(16., 0.8), (24., 0.2)] {
        let start = Spot { edge: graph.edges()[0].clone(), station };
        let mut draws = [heading, 0.8, 0.5].into_iter();
        crowd.prepare_at(&graph, &env, start, Wardrobe::default(),
            &mut || draws.next().unwrap_or(0.5)).unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap();
    }
    for _ in 0..360 {
        crowd.update(&graph, &env, 1./60., &[], None, 1., &mut || 0.5,
            &mut |_| true, &mut |_, _| true).unwrap();
        let a = crowd.people()[0].person();
        let b = crowd.people()[1].person();
        assert!(a.y < 0. && b.y > 0. && (a.x-b.x).hypot(a.y-b.y) >= 0.75);
    }
    assert!(crowd.people()[0].person().x > 3. && crowd.people()[1].person().x < -3.);
    assert!(crowd.walking_stats().keep_right > 0);
}

struct Crossing {
    catalogue: sop_core::signals::Catalogue,
    time: f64,
}
impl Environment for Crossing {
    fn signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> {
        Some((&self.catalogue, self.time))
    }
    fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { Ok(0) }
    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> { Ok(false) }
    fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> { Ok(None) }
    fn obstacles(&self, _: f64, _: f64, _: f64, _: &mut dyn FnMut(Obstruction)) -> Result<(), Error> { Ok(()) }
}

#[test]
fn red_holds_at_entry_and_never_strands_a_walker_in_the_road() {
    use sop_core::signals::{Catalogue, Definitions, Junction, WalkHead, WalkSignal};
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"approach","u":"a","v":"b","hw":"footway","width":3,"pts":[[-10,0],[0,0]]},
        {"id":"crossing","u":"c","v":"b","hw":"footway","width":3,"pts":[[15,0],[0,0]]}
    ])).unwrap()).unwrap();
    let defs = Definitions {
        junctions: vec![Junction { green: [10., 10.], offset: 0. }],
        walks: vec![WalkSignal { edge: "drive-edge".into(), heads: vec![WalkHead {
            junction: 0, phase: 0, point: [0., 1.], heading: std::f64::consts::PI,
        }] }],
        ..Default::default()
    };
    let mut env = Crossing {
        catalogue: Catalogue::prepare(graph.budget(), defs, Default::default()).unwrap(),
        time: 18.,
    };
    assert!(env.catalogue.crossing([0.,0.], std::f64::consts::FRAC_PI_2).is_none());
    assert!(env.catalogue.crossing([0.,0.], std::f64::consts::PI).is_none());
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let start = Spot { edge: graph.edges()[0].clone(), station: 9. };
    crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
    crowd.admit(&ids, &mut |_| true).unwrap();
    for frame in 0..540 {
        if frame == 300 { env.time = 1.; }
        if frame == 360 { env.time = 18.; }
        crowd.update(&graph, &env, 1./60., &[], None, 1., &mut || 0.5,
            &mut |_| true, &mut |_, _| true).unwrap();
        let p = crowd.people()[0].person();
        if (60..300).contains(&frame) {
            assert_eq!(p.edge.raw().id, "crossing");
            assert_eq!((p.station, p.pace, p.stuck), (15., 0., 0.));
            assert!(p.x <= 0.);
        }
    }
    assert!(crowd.people()[0].person().x > 4.);
    assert!(crowd.walking_stats().red_wait_steps >= 240);
}

#[test]
fn two_junction_lookahead_prefers_continuation_over_a_hidden_dead_end() {
    for connected in [false, true] {
        let mut graph = WalkGraph::default();
        let mut edges = json!([
            {"id":"in","u":"a","v":"b","hw":"footway","width":3,"pts":[[-5,0],[0,0]]},
            {"id":"left","u":"b","v":"l","hw":"footway","width":3,"pts":[[0,0],[0,5]]},
            {"id":"right","u":"b","v":"r","hw":"footway","width":3,"pts":[[0,0],[0,-5]]},
            {"id":"l2","u":"l","v":"ll","hw":"footway","width":3,"pts":[[0,5],[0,10]]},
            {"id":"r2","u":"r","v":"rr","hw":"footway","width":3,"pts":[[0,-5],[0,-10]]}
        ]);
        if connected {
            edges.as_array_mut().unwrap().push(json!({"id":"r3","u":"rr","v":"rrr","hw":"footway","width":3,"pts":[[0,-10],[0,-15]]}));
        }
        let _batch = graph.add_batch(serde_json::from_value(edges).unwrap()).unwrap();
        let env = Env { def: &Value::Null, obstacles: &Value::Null };
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
        let start = Spot { edge: graph.edges()[0].clone(), station: 5. };
        crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap();
        crowd.update(&graph, &env, 1./60., &[], None, 1., &mut || 0.45,
            &mut |_| true, &mut |_, _| true).unwrap();
        assert_eq!(crowd.people()[0].person().edge.raw().id, if connected { "right" } else { "left" });
        assert_eq!(crowd.walking_stats().planned_turns, 1);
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

struct Street {
    lights: sop_core::signals::Catalogue,
    road: bool,
    fence: bool,
    car: bool,
}
impl Environment for Street {
    fn signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> { Some((&self.lights, 1.)) }
    fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { Ok(0) }
    fn fence(&self, _: f64, y: f64, r: f64, _: f64) -> Result<bool, Error> {
        Ok(self.fence && y.abs() <= r)
    }
    fn road(&self, _: f64, y: f64) -> Result<Option<bool>, Error> {
        Ok(Some(self.road && y.abs() < 2.5))
    }
    fn obstacles(&self, _: f64, _: f64, _: f64, visit: &mut dyn FnMut(Obstruction)) -> Result<(), Error> {
        if self.car {
            visit(Obstruction { x: -18., y: 0., vx: 7., vy: 0., height: None, radius: 1., kind: ObstructionKind::Car });
        }
        Ok(())
    }
}
fn street(graph: &WalkGraph) -> Street {
    Street {
        lights: sop_core::signals::Catalogue::prepare(graph.budget(), Default::default(), Default::default()).unwrap(),
        road: true, fence: false, car: false,
    }
}

#[test]
fn shortcuts_cross_only_clear_ground_or_a_gap_in_midblock_traffic() {
    use sop_core::signals::{Catalogue, Definitions, Junction, WalkHead, WalkSignal};
    for (road, fence, car, light) in [
        (true, false, false, false),
        (true, true, false, false),
        (true, false, true, false),
        (false, false, false, false),
        (true, false, false, true),
    ] {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(json!([
            {"id":"here","u":"a","v":"b","hw":"footway","width":2,"pts":[[-20,-4],[20,-4]]},
            {"id":"there","u":"c","v":"d","hw":"footway","width":2,"pts":[[-20,4],[20,4]]}
        ])).unwrap()).unwrap();
        let mut env = Street { road, fence, car, ..street(&graph) };
        if light {
            let defs = Definitions {
                junctions: vec![Junction { green: [10., 10.], offset: 0. }],
                walks: vec![WalkSignal { edge: "drive-edge".into(), heads: vec![WalkHead {
                    junction: 0, phase: 0, point: [12., 3.], heading: 0.,
                }] }],
                ..Default::default()
            };
            env.lights = Catalogue::prepare(graph.budget(), defs, Default::default()).unwrap();
        }
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
        crowd.set_destinations([0.;2], [[5.,30.]].into_iter());
        let start = Spot { edge: graph.edges()[0].clone(), station: 20. };
        crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap();
        for _ in 0..350 {
            let before = crowd.people()[0].person().y;
            crowd.update(&graph, &env, 0.02, &[], None, 1., &mut || 0.5,
                &mut |_| true, &mut |_, _| true).unwrap();
            assert!((before-crowd.people()[0].person().y).abs() < 0.06);
        }
        let clear = !fence && !car && !light;
        assert_eq!(crowd.walking_stats().midblock, u64::from(road && clear));
        assert_eq!(crowd.walking_stats().shortcuts, u64::from(!road && clear));
        assert_eq!(crowd.people()[0].person().edge.raw().id, if clear {"there"} else {"here"});
    }
}

#[test]
fn unlit_crossing_waits_for_approaching_vehicle_then_resumes() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"cross","u":"a","v":"b","hw":"footway","width":2,"pts":[[0,-4],[0,4]]}
    ])).unwrap()).unwrap();
    let mut env = Street { car:true, ..street(&graph) };
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let start = Spot { edge: graph.edges()[0].clone(), station: 0. };
    crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
    crowd.admit(&ids, &mut |_| true).unwrap();
    for frame in 0..240 {
        env.car = frame < 120;
        crowd.update(&graph, &env, 0.02, &[], None, 1., &mut || 0.5,
            &mut |_| true, &mut |_, _| true).unwrap();
        if env.car { assert_eq!(crowd.people()[0].person().station, 0.); }
    }
    assert!(crowd.walking_stats().traffic_waits > 0);
    assert!(crowd.people()[0].person().station > 2.);
}

#[test]
fn goal_can_require_an_initial_turn_away_from_the_destination() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"start","u":"a","v":"b","hw":"footway","width":2,"pts":[[-20,0],[0,0]]},
        {"id":"dead","u":"b","v":"c","hw":"footway","width":2,"pts":[[0,0],[12,0]]},
        {"id":"away","u":"b","v":"d","hw":"footway","width":2,"pts":[[0,0],[-3,8]]},
        {"id":"across","u":"d","v":"e","hw":"footway","width":2,"pts":[[-3,8],[30,8]]},
        {"id":"back","u":"e","v":"f","hw":"footway","width":2,"pts":[[30,8],[30,0]]}
    ])).unwrap()).unwrap();
    let env = Env { def: &Value::Null, obstacles: &Value::Null };
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    crowd.set_destinations([0.;2], [[30.,0.]].into_iter());
    let start = Spot { edge: graph.edges()[0].clone(), station: 20. };
    crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
    crowd.admit(&ids, &mut |_| true).unwrap();
    for frame in 0..2000 {
        crowd.update(&graph, &env, 0.02, &[], None, 1., &mut || 0.01,
            &mut |_| true, &mut |_, _| true).unwrap();
        if frame == 0 { assert_eq!(crowd.people()[0].person().edge.raw().id, "away"); }
    }
    assert_eq!(crowd.walking_stats().goal_turns, 1);
    assert_eq!(crowd.walking_stats().arrivals, 1);
}

#[test]
fn opposing_streams_clear_both_halves_of_the_andel_track_crossing() {
    // At Anděl two short footways leave the same vertex on the tracks.
    // The local path normal flips at that vertex. Approach from both
    // pavements, keeping the walkers in sight for the whole crossing.
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"south","u":"a","v":"south","hw":"footway","width":3,"pts":[[0,-60],[0,-3.95]]},
        {"id":"down","u":"rails","v":"south","hw":"footway","width":3,"pts":[[-0.25,0],[-0.17,-1.76],[0,-3.95]]},
        {"id":"up","u":"rails","v":"north","hw":"footway","width":3,"pts":[[-0.25,0],[-0.43,3.83]]},
        {"id":"north","u":"b","v":"north","hw":"footway","width":3,"pts":[[-0.43,60],[-0.43,3.83]]}
    ])).unwrap()).unwrap();
    const N: usize = 20;
    for (direction, approach) in [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)] {
        let ids = CityIds::new(graph.budget(), N).unwrap();
        let env = Env { def: &Value::Null, obstacles: &Value::Null };
        let mut crowd = Crowd::new(&graph, Limits { people: N, ..Default::default() }).unwrap();
        for i in 0..N {
            let start = Spot {
                edge: graph.edges()[if i % 2 == direction { 0 } else { 3 }].clone(),
                station: 54. - (i / 2) as f64 * 1.19,
            };
            let lane = [0.18, 0.6, 0.38, 0.74, 0.05][i % 5];
            let side = match approach {
                0 => 0.8,
                1 => 0.2,
                _ => [0.8, 0.2, 0.2, 0.8][i % 4],
            };
            let mut draws = [0.8, side, lane].into_iter();
            crowd.prepare_at(&graph, &env, start, Wardrobe::default(),
                &mut || draws.next().unwrap_or(0.5)).unwrap();
            crowd.admit(&ids, &mut |_| true).unwrap();
        }
        let mut clearance = f64::INFINITY;
        for _ in 0..1800 {
            crowd.update(&graph, &env, 1./60., &[], None, 1., &mut || 0.5,
                &mut |_| true, &mut |_, _| true).unwrap();
            for (i, current) in crowd.people().iter().enumerate() {
                let a = current.person();
                for other in &crowd.people()[..i] {
                    let b = other.person();
                    clearance = clearance.min((a.x-b.x).hypot(a.y-b.y));
                }
            }
        }
        let mut crossed = 0;
        for (i, person) in crowd.people().iter().enumerate() {
            let p = person.person();
            let beyond = if i % 2 == direction { p.y } else { -p.y };
            crossed += usize::from(beyond > 4.);
        }
        assert_eq!(crossed, N, "reversal or stall in stream {direction}/{approach}");
        assert!(clearance >= 0.55, "overlap in stream {direction}/{approach}: {clearance}");
    }
}

#[test]
fn single_file_waits_until_the_other_walker_exits() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"narrow","u":"a","v":"b","hw":"footway","width":1,"pts":[[0,0],[8,0]]},
        {"id":"outside","u":"b","v":"c","hw":"footway","width":4,"pts":[[8,0],[30,0]]}
    ])).unwrap()).unwrap();
    let ids = CityIds::new(graph.budget(), 2).unwrap();
    let env = Env { def: &Value::Null, obstacles: &Value::Null };
    let mut crowd = Crowd::new(&graph, Limits { people: 2, ..Default::default() }).unwrap();
    for (station, heading) in [(2., 0.8), (8., 0.2)] {
        let start = Spot { edge: graph.edges()[0].clone(), station };
        let mut draws = [heading, 0.8, 0.5].into_iter();
        crowd.prepare_at(&graph, &env, start, Wardrobe::default(),
            &mut || draws.next().unwrap_or(0.5)).unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap();
    }
    for frame in 0..400 {
        crowd.update(&graph, &env, 0.02, &[], None, 1., &mut || 0.5,
            &mut |_| true, &mut |_, _| true).unwrap();
        if frame < 100 { assert_eq!(crowd.people()[1].person().station, 8.); }
    }
    assert!(crowd.walking_stats().narrow_waits > 0);
    assert!(crowd.people()[0].person().x > 8.);
    assert!(crowd.people()[1].person().x < 6.);
}

#[test]
fn residential_crossing_finishes_on_opposite_pavement() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"street","u":"a","v":"b","hw":"residential","width":6,"pts":[[-40,0],[40,0]]}
    ])).unwrap()).unwrap();
    let mut env = street(&graph);
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let start = Spot { edge: graph.edges()[0].clone(), station: 40. };
    crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
    crowd.admit(&ids, &mut |_| true).unwrap();
    let y = crowd.people()[0].person().y;
    crowd.set_destinations([0.;2], [[5., -30.*y.signum()]].into_iter());
    for frame in 0..500 {
        // A vehicle appears after the initial decision, before reaching the kerb.
        env.car = (1..80).contains(&frame);
        crowd.update(&graph, &env, 0.02, &[], None, 1., &mut || 0.5,
            &mut |_| true, &mut |_, _| true).unwrap();
        if env.car { assert!(crowd.people()[0].person().y.abs() >= 2.5); }
    }
    assert_eq!(crowd.walking_stats().midblock, 1);
    assert_eq!(crowd.walking_stats().midblock_completed, 1);
    let end = crowd.people()[0].person();
    assert!(end.y.abs()>2.5 && end.y*y<0.);
    assert!(end.x>4.);
}

#[test]
fn phones_are_staggered_and_more_common_at_stops_than_on_foot() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"path","u":"a","v":"b","hw":"footway","width":2,"pts":[[0,0],[40,0]]}
    ])).unwrap()).unwrap();
    let env = Env { def: &Value::Null, obstacles: &Value::Null };
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let start = Spot { edge: graph.edges()[0].clone(), station: 20. };
    crowd.prepare_at(&graph, &env, start, Wardrobe::default(), &mut || 0.7).unwrap();
    let mut person = crowd.pending().unwrap().clone();
    person.state = State::Hold;
    person.pace = 0.;
    let mut waiting = 0;
    for id in 1..=100 {
        person.hold = Some(Hold::ordinary(id, person.x, person.y, 0.));
        waiting += usize::from(person.texting(9.) == Some(true));
        assert_eq!((0..30).filter(|&t| person.texting(t as f64) == Some(true)).count(), 24);
    }
    assert!((78..=82).contains(&waiting));
    person.state = State::Walk;
    person.hold = None;
    person.pace = 1.4;
    for id in 1..=100 {
        person.serial = id;
        let glances = (0..120).filter(|&t| person.texting(t as f64) == Some(true)).count();
        assert!((3..=18).contains(&glances));
    }
    person.state = State::Flee;
    assert_eq!(person.texting(0.), None);
}
