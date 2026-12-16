use super::*;
use crate::{
    city_identity::CityIds,
    traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic},
};

fn graph(loop_back: bool) -> (DriveGraph, DriveBatch) {
    let mut g = DriveGraph::default();
    let mut edges = vec![
        ("pickup", "a", "b", [[0., 0.], [100., 0.]]),
        ("island", "i", "j", [[10., 15.], [110., 15.]]),
        ("approach", "c", "a", [[-150., 0.], [0., 0.]]),
    ];
    if loop_back {
        edges.push(("return", "b", "a", [[100., 0.], [0., 0.]]));
    }
    let batch = g
        .add_batch(
            edges
                .into_iter()
                .map(|(id, u, v, pts)| {
                    serde_json::from_value(serde_json::json!({
        "id":id,"u":u,"v":v,"pts":pts,"hw":"residential","width":6,"lanes":1,"oneway":true
    })).unwrap()
                })
                .collect(),
        )
        .unwrap();
    (g, batch)
}
fn route(g: &DriveGraph, id: &str, s: f64) -> Route {
    Route::new(
        g,
        g.get(id).unwrap().clone(),
        s,
        &mut RouteChoice {
            random: &mut || 0.5,
            pick: None,
        },
        RouteOptions::default(),
        SearchLimits::default(),
    )
    .unwrap()
}
fn stop(g: &DriveGraph) -> Stop {
    Stop::nearest(g, g.edges(), [20., 0.], 30., false)
        .unwrap()
        .unwrap()
}

#[test]
fn pickup_excludes_disconnected_and_passed_lanes_before_allocation() {
    let (mut g, batch) = graph(false);
    let baseline = g.budget().usage().bytes;
    let limits = SearchLimits::default();
    {
        let pickup = Pickup::new(&g, stop(&g), limits).unwrap();
        assert!(!pickup.accepts_spawn(g.get("island").unwrap(), 10.));
        assert!(!pickup.accepts_spawn(g.get("pickup").unwrap(), 30.));
        assert!(pickup.accepts_spawn(g.get("approach").unwrap(), 20.));
        assert!(!pickup.accepts_spawn(g.get("pickup").unwrap(), 15.));
        assert!(pickup.accepts_spawn(g.get("pickup").unwrap(), 14.9));
        let mut t =
            Traffic::new(&g, CityIds::new(g.budget(), 4).unwrap(), Default::default()).unwrap();
        for edge in ["island", "approach"] {
            let sampler = SpawnSampler::new(
                &g,
                vec![g.get(edge).unwrap().clone()],
                SpawnKind::Explicit("taxi".into()),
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
        let candidates = t
            .agents()
            .iter()
            .filter_map(|a| pickup.for_agent(a, [20., 0.], Some(0.)).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].edge().raw().id, "pickup");
        assert_eq!(candidates[0].station(), 20.);
    }
    assert_eq!(baseline, g.budget().usage().bytes);
    assert!(Pickup::new(&g, stop(&g), SearchLimits { nodes: 1, ..limits }).is_err());
    assert_eq!(baseline, g.budget().usage().bytes);
    let gone = stop(&g);
    drop(g.release(batch).unwrap());
    assert!(Pickup::new(&g, gone, limits).is_err());
}

#[test]
fn loop_plan_and_direct_turn_follow_preserve_current_leg_and_rng() {
    let (mut g, batch) = graph(true);
    let target = stop(&g);
    let mut a = route(&g, "pickup", 30.);
    let p = plan(
        &g,
        &a,
        3.,
        Some(target.clone()),
        [20., 0.],
        Default::default(),
    )
    .unwrap()
    .unwrap();
    assert!(p.reached);
    assert_eq!(
        p.edges()
            .iter()
            .map(|e| e.raw().id.as_str())
            .collect::<Vec<_>>(),
        ["return", "pickup"]
    );
    let mut no_rng = RouteChoice {
        random: &mut || panic!("planned route used random"),
        pick: None,
    };
    p.follow(&g, &mut a, &mut no_rng).unwrap();
    assert!(target.left(&a) > 70.);
    let mut b = route(&g, "approach", 0.);
    let d = b.legs()[0].end() + 0.1;
    b.advance(
        &g,
        d,
        &mut RouteChoice {
            random: &mut || 0.5,
            pick: None,
        },
    )
    .unwrap();
    assert!(b.legs()[0].edge().is_none());
    let before = b.station();
    let p = plan(
        &g,
        &b,
        0.,
        Some(target.clone()),
        [20., 0.],
        Default::default(),
    )
    .unwrap()
    .unwrap();
    assert!(p.edges().is_empty());
    p.follow(&g, &mut b, &mut no_rng).unwrap();
    assert!(b.legs()[0].edge().is_none());
    assert_eq!(before, b.station());
    assert!(target.left(&b).is_finite());
    drop(g.release(batch).unwrap());
}

#[test]
fn partial_destination_and_failed_plan_leave_no_unpaid_path() {
    let (mut g, batch) = graph(false);
    let mut a = route(&g, "pickup", 20.);
    let before = g.budget().usage().bytes;
    let p = plan(&g, &a, 0., None, [1000., 0.], Default::default())
        .unwrap()
        .unwrap();
    assert!(!p.reached);
    assert_eq!(p.stop.station(), 98.);
    drop(p);
    for limits in [
        SearchLimits {
            nodes: 0,
            ..Default::default()
        },
        SearchLimits {
            heap_entries: 0,
            ..Default::default()
        },
        SearchLimits {
            bytes: 1,
            ..Default::default()
        },
    ] {
        assert!(plan(&g, &a, 0., None, [1000., 0.], limits).is_err());
        assert_eq!(g.budget().usage().bytes, before);
    }
    let (mut foreign, other) = graph(false);
    assert!(Pickup::new(&g, stop(&foreign), Default::default()).is_err());
    assert!(
        plan(
            &g,
            &a,
            0.,
            Some(stop(&foreign)),
            [0., 0.],
            Default::default()
        )
        .is_err()
    );
    let p = plan(&g, &a, 0., Some(stop(&g)), [0., 0.], Default::default())
        .unwrap()
        .unwrap();
    let mut choice = RouteChoice {
        random: &mut || 0.5,
        pick: None,
    };
    a.advance(&g, 1., &mut choice).unwrap();
    assert!(p.follow(&g, &mut a, &mut choice).is_err());
    assert_eq!(g.budget().usage().bytes, before);
    drop(g.release(batch).unwrap());
    drop(foreign.release(other).unwrap());
}

#[test]
fn reverse_pickup_matches_directed_closure_across_branches_cycles_and_islands() {
    let (mut g, _batch) = graph(false);
    // Each island has two directions, duplicate destinations and a self
    // loop. Only the even-numbered components have a route to the kerb.
    let mut list = Vec::new();
    for i in 0..64 {
        let start = format!("junction-{i}");
        let other = format!("crossing-{i}");
        let exit = if i % 2 == 0 { "a" } else { "i" };
        for (j, (u, v)) in [
            (start.as_str(), other.as_str()),
            (&other, &start),
            (&other, &other),
            (&start, exit),
            ("b", &other),
        ].into_iter().enumerate() {
            list.push(serde_json::from_value(serde_json::json!({
                "id":format!("edge-{i}-{j}"), "u":u,"v":v,
                "pts":[[0.,100.],[100.,100.]],"hw":"residential",
                "width":6,"lanes":1,"oneway":true
            })).unwrap());
        }
    }
    let more = g.add_batch(list).unwrap();
    let baseline = g.budget().usage().bytes;
    for target in g.edges().iter().step_by(7) {
        let mut expected = HashSet::from([target.raw().u.as_str()]);
        loop {
            let before = expected.len();
            for e in g.edges() {
                if expected.contains(e.raw().v.as_str()) {
                    expected.insert(&e.raw().u);
                }
            }
            if before == expected.len() {break;}
        }
        let stop = Stop { edge: target.clone(), station: 20. };
        let pickup = Pickup::new(&g, stop, SearchLimits::default()).unwrap();
        assert_eq!(pickup.reached, expected);
    }
    assert_eq!(g.budget().usage().bytes, baseline);
    let tiny = SearchLimits { bytes: 32, ..Default::default() };
    assert!(Pickup::new(&g, stop(&g), tiny).is_err());
    assert_eq!(g.budget().usage().bytes, baseline);
    drop(g.release(more).unwrap());
    assert_eq!(Pickup::new(&g, stop(&g), Default::default()).unwrap().reached,
        HashSet::from(["a","c"]));
}
