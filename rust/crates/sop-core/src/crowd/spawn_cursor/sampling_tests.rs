use super::*;

struct Street;
impl Environment for Street {
    fn cell(&self, x: f64, _: f64) -> Result<u8, Error> {
        Ok(if x > 90. { 255 } else { 0 })
    }
    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
        Ok(false)
    }
    fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
        Ok(None)
    }
    fn obstacles(
        &self,
        _: f64,
        _: f64,
        _: f64,
        _: &mut dyn FnMut(Obstruction),
    ) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
fn frozen_selection_matches_the_scan_at_rounding_boundaries_and_work_limits() {
    let rows: Vec<_> = (0..512)
        .map(|i| {
            let length = 0.5 + f64::from(i * 37 % 97) * 0.731;
            serde_json::json!({"id":format!("e{i}"),"u":format!("a{i}"),"v":format!("b{i}"),
            "hw":"footway","width":4,"pts":[[0,i],[length,i]]})
        })
        .collect();
    let mut graph = WalkGraph::default();
    let _batch = graph
        .add_batch(serde_json::from_value(serde_json::Value::Array(rows)).unwrap())
        .unwrap();
    let crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let before = graph.budget().usage().bytes;
    // Constructor order and membership can differ from the live index.
    let edges: Vec<_> = graph.edges().iter().rev().skip(5).cloned().collect();
    let topology = PopulationTopology::prepare(&graph, &edges).unwrap();
    let cursor = crowd
        .begin_population_constructor_with_topology(&graph, &topology)
        .unwrap();
    let total: f64 = edges.iter().map(|e| e.path().length()).sum();
    let check = |u: f64, allowance: usize| {
        let expected = Queries::new(&Street, allowance);
        let mut x = expected.random(&mut || u) * total;
        let mut selected = Some(&edges[0]);
        for edge in &edges {
            if !expected.charge() {
                selected = None;
                break;
            }
            x -= edge.path().length();
            if x < 0. {
                selected = Some(edge);
                break;
            }
        }
        let actual = Queries::new(&Street, allowance);
        let mut draws = 0;
        let choice = cursor_anywhere(&cursor, &actual, &mut || {
            draws += 1;
            u
        });
        assert_eq!(draws, usize::from(allowance > 0));
        assert_eq!(choice.map(|e| e.serial()), selected.map(|e| e.serial()));
        assert_eq!(actual.left.get(), expected.left.get());
        assert_eq!(actual.fault.get(), expected.fault.get());
    };
    for i in 0..1024 {
        let u = (f64::from(i) + 0.5) / 1024.;
        check(u, 100_000);
        check(u, i as usize % 512);
    }
    let mut sum = 0.;
    for edge in &edges {
        sum += edge.path().length();
        let u = sum / total;
        for value in [u.next_down(), u, u.next_up()] {
            check(value, 100_000);
        }
    }
    drop((cursor, topology));
    assert_eq!(graph.budget().usage().bytes, before);
}

#[test]
fn live_spots_match_snapshot_draws_work_neighbours_and_rejections() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"reverse","u":"a","v":"join","hw":"footway","width":4,"pts":[[0,0],[20,0]]},
        {"id":"inside","u":"join","v":"sealed","hw":"footway","width":4,"pts":[[100,0],[120,0]]},
        {"id":"second","u":"join","v":"c","hw":"footway","width":4,"pts":[[0,4],[20,4]]}
    ])).unwrap()).unwrap();
    let run = |live: bool| {
        let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut actor = None;
        let mut history = Vec::new();
        let mut batch = ScatterBatch::new(&graph);
        // The near endpoint has two exits in insertion order. The sealed
        // endpoint must draw length-weighted alternatives from the index.
        for (station, accept, first) in [
            (5., true, 0.125), (15., true, 0.5), (15., false, 0.125),
            (15., true, 1. / 3.), (5., true, 0.875),
        ] {
            let spot = Spot { edge: graph.edges()[1].clone(), station };
            let mut draws = Vec::new();
            let mut random = || {
                let v: f64 = if draws.is_empty() { first } else { 0.875 };
                draws.push(v.to_bits());
                v
            };
            let progress = if live {
                crowd.place_ambient_spot(&graph, actor, spot, &Street, Wardrobe::default(),
                    &mut random, &mut |_| Ok(accept))
            } else {
                let mut c = batch.begin(&crowd, actor, spot).unwrap();
                crowd.advance_ambient_cursor(&mut c, &Street, Wardrobe::default(),
                    &mut random, &mut |_| Ok(accept))
            }.unwrap();
            assert_eq!(progress == SpawnProgress::Ready, accept);
            if actor.is_none() {
                actor = crowd.admit(&ids, &mut |_| true).unwrap();
            }
            assert_eq!(Some(crowd.people()[0].id()), actor);
            let p = crowd.people()[0].person();
            if station == 5. {
                assert!(Arc::ptr_eq(&p.edge, &graph.edges()[0]));
                assert!(!p.forward);
            } else {
                assert!(!draws.is_empty());
            }
            history.push((progress, draws, crowd.last_work(), p.serial, p.appearance.clone(),
                p.edge.serial(), p.forward, [p.station, p.x, p.y, p.heading].map(f64::to_bits)));
        }
        history
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn held_scatter_keeps_old_exit_while_live_spot_uses_replacement_without_a_snapshot() {
    let mut graph = WalkGraph::default();
    let inside = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"inside","u":"a","v":"join","hw":"footway","width":4,"pts":[[100,0],[120,0]]}
    ])).unwrap()).unwrap();
    let add_exit = |graph: &mut WalkGraph, id: &str| {
        graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":id,"u":"join","v":id,"hw":"footway","width":4,"pts":[[0,0],[20,0]]}
        ])).unwrap()).unwrap()
    };
    let old = add_exit(&mut graph, "old");
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    let spot = Spot { edge: inside.edges()[0].clone(), station: 15. };
    let mut held = ScatterBatch::new(&graph).begin(&crowd, None, spot.clone()).unwrap();
    let bounds = side_bounds(&old.edges()[0]);
    let progress = crowd.advance_spawn_at_cursor(&mut held, &Street, Wardrobe::default(),
        &mut || 0.25, &mut |b| b != bounds).unwrap();
    assert_eq!(progress, SpawnProgress::Support(bounds));
    assert_eq!(held.support_choice().unwrap().0, "adjacent");
    graph.release(old).unwrap();
    let new = add_exit(&mut graph, "new");
    crowd.sync_graph(&graph).unwrap();
    let progress = crowd.advance_spawn_at_cursor(&mut held, &Street, Wardrobe::default(),
        &mut || panic!("held constructor rerolled"), &mut |_| true).unwrap();
    assert_eq!(progress, SpawnProgress::Ready);
    assert_eq!(crowd.pending().unwrap().edge.raw().id, "old");
    let id = crowd.admit(&ids, &mut |_| true).unwrap().unwrap();

    // Warm both surveys so the only storage at stake is a graph snapshot.
    let q = Queries::new(&Street, 100_000);
    assert!(crowd.indoor(&q, &spot.edge, true));
    assert!(!crowd.indoor(&q, &new.edges()[0], true));
    let budget = graph.budget();
    let _blocker = budget.reserve_memory(budget.limits().bytes - budget.usage().bytes).unwrap();
    assert!(matches!(ScatterBatch::new(&graph).begin(&crowd, Some(id), spot.clone()), Err(Error::Limit(_))));
    let progress = crowd.place_ambient_spot(&graph, Some(id), spot, &Street, Wardrobe::default(),
        &mut || panic!("exit requires no draws"), &mut |_| Ok(true)).unwrap();
    assert_eq!(progress, SpawnProgress::Ready);
    assert!(Arc::ptr_eq(&crowd.people()[0].person().edge, &new.edges()[0]));
}

#[test]
fn repeated_side_bounds_recheck_admission_and_change_with_the_edge() {
    let mut graph = WalkGraph::default();
    let batch = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"a","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[12,5],[20,0]]},
        {"id":"b","u":"b","v":"c","hw":"footway","width":6,"pts":[[20,0],[20,70]]}
    ])).unwrap()).unwrap();
    let [a, b] = [&batch.edges()[0], &batch.edges()[1]];
    let mut sides = SideBounds::default();
    let mut requests = Vec::new();
    for (edge, accept) in [(a, true), (a, false), (b, false), (b, true), (a, false)] {
        let missing = sides.support(edge, &mut |bounds| {
            requests.push(bounds);
            accept
        });
        assert_eq!(missing, (!accept).then(|| side_bounds(edge)));
    }
    let (a, b) = (side_bounds(a), side_bounds(b));
    assert_ne!(a, b);
    assert_eq!(requests, [a, a, b, b, a]);
}

#[test]
fn only_fresh_indoor_rejections_can_skip_support() {
    let mut graph = WalkGraph::default();
    let _batch = graph
        .add_batch(
            serde_json::from_value(serde_json::json!([
                {"id":"outside","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]},
                {"id":"inside","u":"c","v":"d","hw":"footway","width":4,"pts":[[100,0],[120,0]]}
            ]))
            .unwrap(),
        )
        .unwrap();
    let inside = &graph.edges()[1];
    let outside = &graph.edges()[0];
    let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let q = Queries::new(&Street, 100_000);
    assert!(crowd.indoor(&q, inside, true));
    assert!(!crowd.indoor(&q, outside, true));
    let mut sides = SideBounds::default();
    let blocked = |edge: &Arc<WalkEdge>| SpawnProgress::Support(side_bounds(edge));
    let mode = Mode::Add;
    assert_eq!(
        crowd.placement_indoor(mode, &mut sides, inside, &q, &mut |_| panic!("cached rejection")),
        Ok(true)
    );
    assert_eq!(
        crowd.placement_indoor(Mode::Callback, &mut sides, inside, &q, &mut |_| false),
        Err(blocked(inside))
    );
    assert_eq!(
        crowd.placement_indoor(mode, &mut sides, outside, &q, &mut |_| false),
        Err(blocked(outside))
    );
    // Four failed alternatives still require real positioning on the last edge.
    let spot = Spot {
        edge: inside.clone(),
        station: 5.,
    };
    let mut cursor = ScatterBatch::new(&graph).begin(&crowd, None, spot).unwrap();
    let progress = crowd
        .advance_spawn_at_cursor(
            &mut cursor,
            &Street,
            Wardrobe::default(),
            &mut || 0.75,
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(progress, blocked(inside));
    assert_eq!((cursor.phase, cursor.loops), (Phase::Position, 4));
    assert!(crowd.pending().is_none());
    assert_eq!(
        crowd
            .advance_spawn_at_cursor(
                &mut cursor,
                &Street,
                Wardrobe::default(),
                &mut || panic!("held choice rerolled"),
                &mut |_| true
            )
            .unwrap(),
        SpawnProgress::Ready
    );
    crowd.clock += 3.;
    assert_eq!(
        crowd.placement_indoor(mode, &mut sides, inside, &q, &mut |_| false),
        Err(blocked(inside))
    );
}

// CPU-only control for the six tiles around the railway arrival. Both paths
// use the same cursor function. The private cursor has no shared index.
#[test]
#[ignore = "requires a Prague survey and an optimized build"]
fn arrival_edge_selection_cost() {
    use std::{hint::black_box, path::PathBuf, time::Instant};

    let data = std::env::var_os("SOP_PRAGUE_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
        });
    let mut graph = WalkGraph::default();
    let mut batches = Vec::new();
    for tile in ["60_61", "60_62", "60_63", "61_61", "61_62", "61_63"] {
        let bytes = std::fs::read(data.join(format!("tiles/{tile}.json"))).unwrap();
        let mut tile: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        batches.push(
            graph
                .add_batch(serde_json::from_value(tile["walk"].take()).unwrap())
                .unwrap(),
        );
    }
    let crowd = Crowd::new(&graph, Limits::default()).unwrap();
    let scan = crowd.begin_population_constructor(&graph).unwrap();
    let start = Instant::now();
    let topology = PopulationTopology::prepare(&graph, graph.edges()).unwrap();
    let build = start.elapsed();
    let indexed = crowd
        .begin_population_constructor_with_topology(&graph, &topology)
        .unwrap();
    let mut seed = 11u32;
    let draws: Vec<_> = (0..2400)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(seed) / 4294967296.
        })
        .collect();
    let sample = |cursor: &SpawnAtCursor| {
        let mut selected = Vec::with_capacity(draws.len());
        let start = Instant::now();
        for &u in &draws {
            let q = Queries::new(&Street, 100_000);
            let edge = cursor_anywhere(black_box(cursor), &q, &mut || u).unwrap();
            selected.push((edge.serial(), q.left.get()));
        }
        (start.elapsed(), selected)
    };
    assert_eq!(sample(&scan).1, sample(&indexed).1);
    eprintln!(
        "{} edges, {} draws, shared topology preparation {build:?}, {} length bytes",
        graph.edges().len(),
        draws.len(),
        std::mem::size_of_val(&topology.reach[..])
    );
    for i in 0..6 {
        let (a, b) = if i % 2 == 0 {
            (sample(&scan), sample(&indexed))
        } else {
            let b = sample(&indexed);
            (sample(&scan), b)
        };
        assert_eq!(a.1, b.1);
        eprintln!("pass {i} scan {:?}, indexed {:?}", a.0, b.0);
    }
}

#[test]
fn placement_bounds_cover_lateral_and_thin_probes_without_end_tiles() {
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"straight","u":"a","v":"b","hw":"footway","width":4,"pts":[[4,20],[245,20]]},
        {"id":"bend","u":"b","v":"c","hw":"footway","width":4,"pts":[[245,20],[245,55],[260,74],[260,74],[250,74]]}
    ])).unwrap()).unwrap();
    let crowd = Crowd::new(&graph, Limits::default()).unwrap();
    for edge in graph.edges() {
        let bounds = side_bounds(edge);
        if edge.path().length() > 200. {
            // The old ten-metre end padding demanded both adjacent tiles.
            assert!(bounds[0][0] > 0. && bounds[1][0] < 250.);
            assert_eq!((bounds[0][1], bounds[1][1]), (10., 30.));
        }
        let check = |x: f64, y: f64| {
            assert!(x >= bounds[0][0] && x <= bounds[1][0]);
            assert!(y >= bounds[0][1] && y <= bounds[1][1]);
        };
        struct Probe<F>(F);
        impl<F: Fn(f64, f64)> Environment for Probe<F> {
            fn cell(&self, x: f64, y: f64) -> Result<u8, Error> {
                (self.0)(x, y);
                Ok(if (x + y).floor() as i32 % 5 == 0 {
                    255
                } else {
                    0
                })
            }
            fn road(&self, x: f64, y: f64) -> Result<Option<bool>, Error> {
                (self.0)(x, y);
                Ok(None)
            }
            fn obstacles(
                &self,
                x: f64,
                y: f64,
                r: f64,
                _: &mut dyn FnMut(Obstruction),
            ) -> Result<(), Error> {
                (self.0)(x - r, y - r);
                (self.0)(x + r, y + r);
                Ok(())
            }
            fn fence(&self, x: f64, y: f64, r: f64, _: f64) -> Result<bool, Error> {
                (self.0)(x - r, y - r);
                (self.0)(x + r, y + r);
                Ok(false)
            }
        }
        let env = Probe(check);
        let q = Queries::new(&env, 1_000_000);
        assert!(crowd.measure_sides(&q, edge).is_some());
        // Also cover both signs at the full lateral reach with query padding.
        for n in 0..=500 {
            let p = edge.path().at(edge.path().length() * n as f64 / 500.);
            for d in [-8., 8.] {
                let x = p.x + p.ang.sin() * d;
                let y = p.y - p.ang.cos() * d;
                check(x - 2., y - 2.);
                check(x + 2., y + 2.);
            }
        }
    }
}

#[test]
fn fresh_relocation_retry_uses_the_same_twenty_alternatives_and_no_extra_draws() {
    use crate::city_identity::CityIds;
    let mut graph = WalkGraph::default();
    let batch = graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"long","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[0,75],[0,75],[75,75],[75,225]]},
        {"id":"inside","u":"c","v":"d","hw":"footway","width":4,"pts":[[100,0],[120,0]]}
    ])).unwrap()).unwrap();
    let long = batch.edges()[0].clone();
    let inside = batch.edges()[1].clone();
    let mut crowd = Crowd::new(
        &graph,
        Limits {
            people: 2,
            ..Default::default()
        },
    )
    .unwrap();
    let ids = CityIds::new(graph.budget(), 2).unwrap();
    let mut first = crowd
        .begin_population_add(
            &graph,
            Spot {
                edge: long.clone(),
                station: 0.,
            },
        )
        .unwrap();
    assert_eq!(
        crowd
            .advance_spawn_at_cursor(
                &mut first,
                &Street,
                Wardrobe::default(),
                &mut || 0.25,
                &mut |_| true
            )
            .unwrap(),
        SpawnProgress::Ready
    );
    let id = crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
    let q = Queries::new(&Street, 100_000);
    assert!(crowd.indoor(&q, &inside, true));
    let mut cursor = crowd
        .begin_population_relocate(
            &graph,
            id,
            Spot {
                edge: inside,
                station: 4.,
            },
        )
        .unwrap();
    let mut draws = 0;
    let bounds = retry_bounds(&long, 75.);
    assert!(bounds[0][1] > 50. && bounds[1][1] < 100.);
    let result = crowd
        .advance_spawn_at_cursor(
            &mut cursor,
            &Street,
            Wardrobe::default(),
            &mut || {
                draws += 1;
                0.25
            },
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(draws, 2);
    assert_eq!(result, SpawnProgress::Support(bounds));
    let (phase, e, s, n) = cursor.support_choice().unwrap();
    assert_eq!(
        (phase, e.serial(), s, n),
        ("position", long.serial(), 75., 1)
    );
    assert!(crowd.local_retry(&cursor, e));
    crowd.clock += 60.;
    assert!(!crowd.local_retry(&cursor, e));
    crowd.clock -= 60.;
    struct Block([[f64; 2]; 2]);
    impl Environment for Block {
        fn cell(&self, x: f64, y: f64) -> Result<u8, Error> {
            for (i, p) in [x, y].into_iter().enumerate() {
                assert!(self.0[0][i] + 2. <= p && p <= self.0[1][i] - 2.);
            }
            Ok(255)
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            panic!("solid first")
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            panic!("no new side survey")
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            unreachable!()
        }
    }
    for ready in [false, true] {
        let progress = crowd
            .advance_spawn_at_cursor(
                &mut cursor,
                &Block(bounds),
                Wardrobe::default(),
                &mut || panic!("held retry rerolled"),
                &mut |b| {
                    assert_eq!(b, bounds);
                    ready
                },
            )
            .unwrap();
        assert_eq!(
            progress,
            if ready {
                SpawnProgress::Ready
            } else {
                SpawnProgress::Support(bounds)
            }
        );
    }
    assert_eq!(crowd.people()[0].id(), id);
    assert_eq!(crowd.people()[0].person().station, 65.);
}
