#![allow(dead_code)]
#[path = "../src/native_minimap.rs"]
mod native_minimap;
#[path = "../src/navigation.rs"]
mod navigation;
use native_minimap::{Actor, State};
use navigation::KnownRoads;
use sop_core::network::{DriveGraph, RawStreetEdge};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)};}
struct Alloc;
fn allocated() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocated();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn edge(id: &str, u: &str, v: &str, hw: &str, pts: Vec<[f64; 2]>) -> RawStreetEdge {
    serde_json::from_value(serde_json::json!({"id":id,"u":u,"v":v,"hw":hw,"pts":pts,"width":8}))
        .unwrap()
}
fn known() -> KnownRoads {
    KnownRoads {
        known_tiles: 1,
        missing_tiles: 2,
    }
}
#[test]
fn source_raw_points_twins_groups_cadence_and_hidden_clock() {
    let mut graph = DriveGraph::default();
    let roads = graph
        .add_batch(vec![
            edge("main", "a", "b", "primary", vec![[0., 0.], [40., 0.]]),
            edge("reverse", "b", "a", "primary", vec![[40., 0.], [0., 0.]]),
            edge(
                "minor",
                "c",
                "d",
                "residential",
                vec![[0., 10.], [20., 10.]],
            ),
            edge("middle", "e", "f", "secondary", vec![[5., 0.], [5., 20.]]),
        ])
        .unwrap();
    let mut map = State::new().unwrap();
    let actor = Actor {
        x: 0.,
        y: 0.,
        h: 0.,
    };
    map.update(0., true, actor, graph.count(), 1., |c, r, b| {
        assert_eq!(c, [0., 0.]);
        assert_eq!(r, 1260.);
        for e in roads.edges() {
            b.add(e)?;
            b.add(e)?;
        }
        Ok(known())
    })
    .unwrap();
    let layer = map.layer().unwrap();
    assert_eq!(layer.ends, [1, 2, 3]);
    assert_eq!(layer.segments[0].a, [0., 10.]);
    assert_eq!(layer.segments[2].b, [40., 0.]);
    assert_ne!(
        roads.edges()[0].path().pts()[0],
        roads.edges()[0].raw().pts[0]
    );
    assert_eq!(map.status().roads, 3);
    // Hidden update advances neither source clock nor wait.
    map.update(100., false, actor, graph.count() + 1, 1., |_, _, _| {
        panic!("hidden query")
    })
    .unwrap();
    map.update(
        1. / 12.,
        true,
        Actor {
            h: std::f64::consts::FRAC_PI_2,
            ..actor
        },
        graph.count() + 1,
        1.,
        |_, _, _| panic!("early learned query"),
    )
    .unwrap();
    assert_eq!(
        map.frame(960, 640).unwrap().heading,
        std::f32::consts::FRAC_PI_2
    );
    // Native retirement revisions aren't a source graph.count change.
    map.update(2., true, actor, graph.count(), 1., |_, _, _| {
        panic!("retirement query")
    })
    .unwrap();
    map.update(1. / 12., true, actor, graph.count() + 1, 1., |_, _, b| {
        for e in roads.edges() {
            b.add(e)?;
        }
        Ok(known())
    })
    .unwrap();
    assert_eq!(map.status().rebuilds, 2);
    // Exact252m source boundary triggers rebuild; DPR change also recentres.
    map.update(
        1. / 12.,
        true,
        Actor { x: 252., ..actor },
        graph.count() + 1,
        1.,
        |c, _, b| {
            assert_eq!(c, [252., 0.]);
            for e in roads.edges() {
                b.add(e)?;
            }
            Ok(known())
        },
    )
    .unwrap();
    map.update(
        1. / 12.,
        true,
        Actor { x: 253., ..actor },
        graph.count() + 1,
        1.25,
        |c, _, b| {
            assert_eq!(c, [253., 0.]);
            for e in roads.edges() {
                b.add(e)?;
            }
            Ok(known())
        },
    )
    .unwrap();
    assert_eq!(map.frame(960, 640).unwrap().offset, [0., 0.]);
    assert_eq!(map.status().rebuilds, 4);
}
#[test]
fn preparation_refusal_keeps_last_picture_and_real_local_prague_roads() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let index =
        sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
    let tile = sop_world::TileMetadata::decode(
        &std::fs::read(root.join("tiles/2_1.json")).unwrap(),
        &index,
        2,
        1,
    )
    .unwrap();
    let raw = sop_world::navigation::Input::prepare(&tile).unwrap().drive;
    assert!(!raw.is_empty());
    let mut graph = DriveGraph::default();
    let roads = graph.add_batch(raw).unwrap();
    let mut map = State::new().unwrap();
    let actor = Actor {
        x: 2.7,
        y: -184.,
        h: std::f64::consts::FRAC_PI_2,
    };
    map.update(0., true, actor, graph.count(), 1., |_, _, b| {
        for e in roads.edges() {
            b.add(e)?;
        }
        Ok(known())
    })
    .unwrap();
    let old = map.layer().unwrap().segments.to_vec();
    let revision = map.status().revision;
    assert!(map.status().roads > 0 && map.status().segments > 0);
    map.update(3., true, actor, graph.count() + 1, 1., |_, _, _| {
        anyhow::bail!("actual unavailable graph receipt")
    })
    .unwrap_err();
    assert_eq!(map.layer().unwrap().segments, old);
    assert_eq!(map.status().revision, revision);
    assert_eq!(map.status().refusals, 1);
    map.update(1., true, actor, graph.count() + 1, 1., |_, _, _| {
        Ok(KnownRoads {
            known_tiles: 0,
            missing_tiles: 25,
        })
    })
    .unwrap();
    assert_eq!(map.layer().unwrap().segments, old);
    assert!(map.retained_bytes() < 4 * 1024 * 1024);
    let mut huge = DriveGraph::default();
    let batch = huge
        .add_batch(
            (0..5)
                .map(|i| {
                    edge(
                        &format!("long{i}"),
                        &format!("u{i}"),
                        &format!("v{i}"),
                        "residential",
                        (0..16384).map(|p| [p as f64 * 0.1, i as f64]).collect(),
                    )
                })
                .collect(),
        )
        .unwrap();
    assert!(
        map.update(3., true, actor, graph.count() + 2, 1., |_, _, b| {
            for e in batch.edges() {
                b.add(e)?;
            }
            Ok(known())
        })
        .is_err()
    );
    assert_eq!(map.layer().unwrap().segments, old);
    map.reset_scene();
    assert!(map.layer().is_none());
    assert!(map.frame(960, 640).is_none());
}
#[test]
fn ordinary_looks_and_scheduled_picture_refreshes_do_not_allocate() {
    let mut graph = DriveGraph::default();
    let roads = graph
        .add_batch(vec![edge(
            "street",
            "a",
            "b",
            "residential",
            vec![[0., 0.], [40., 0.]],
        )])
        .unwrap();
    let mut map = State::new().unwrap();
    ALLOCS.with(|v| v.set(Some(0)));
    for i in 0..200 {
        map.update(
            1. / 60.,
            true,
            Actor {
                x: i as f64 * 2.,
                y: 0.,
                h: i as f64 * 0.01,
            },
            graph.count() + i,
            1.,
            |_, _, b| {
                for e in roads.edges() {
                    b.add(e)?;
                }
                Ok(known())
            },
        )
        .unwrap();
        std::hint::black_box((map.layer(), map.frame(960, 640), map.status()));
    }
    let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
    assert_eq!(allocations, 0);
    assert!(map.status().rebuilds >= 2);
}

#[test]
fn moving_actual_target_uses_look_cadence_without_road_query_or_allocation() {
    let mut map = State::new().unwrap();
    let actor = Actor {
        x: 10.,
        y: 20.,
        h: 0.,
    };
    map.update_with_target(0., true, actor, 1, 1.25, Some([122., 20.]), |_, _, _| {
        Ok(known())
    })
    .unwrap();
    let frame = map.frame(960, 640).unwrap();
    assert_eq!(frame.goal, Some([112., 0.]));
    assert_eq!(map.status().target, Some([122., 20.]));
    let revision = map.status().revision;
    assert!(
        !map.update_with_target(
            1. / 60.,
            true,
            actor,
            1,
            1.25,
            Some([20., 30.]),
            |_, _, _| panic!("target triggered roads")
        )
        .unwrap()
    );
    assert_eq!(map.frame(960, 640).unwrap(), frame);
    ALLOCS.with(|v| v.set(Some(0)));
    for i in 0..200 {
        map.update_with_target(
            1. / 60.,
            true,
            actor,
            1,
            1.25,
            Some([100. + f64::from(i), 40.]),
            |_, _, _| panic!("moving target rebuilt roads"),
        )
        .unwrap();
        std::hint::black_box(map.frame(960, 640));
    }
    let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
    assert_eq!(allocations, 0);
    assert_eq!(map.status().revision, revision);
    assert_eq!(map.status().rebuilds, 1);
    let old = map.frame(960, 640).unwrap();
    let looks = map.status().looks;
    for target in [[f64::NAN, 0.], [f64::INFINITY, 0.], [16_777_227., 0.]] {
        assert!(
            map.update_with_target(1., true, actor, 1, 1.25, Some(target), |_, _, _| panic!(
                "invalid target queried"
            ))
            .is_err()
        );
        assert_eq!(map.frame(960, 640).unwrap(), old);
        assert_eq!(map.status().looks, looks);
    }
    map.update_with_target(1., false, actor, 1, 1.25, None, |_, _, _| {
        panic!("hidden query")
    })
    .unwrap();
    assert!(map.frame(960, 640).is_none());
    map.update_with_target(1. / 12., true, actor, 1, 1.25, None, |_, _, _| {
        panic!("clear goal rebuilt roads")
    })
    .unwrap();
    assert!(map.frame(960, 640).unwrap().goal.is_none());
    assert_eq!(map.status().revision, revision);
    map.reset_scene();
    assert!(map.status().target.is_none());
    assert!(map.frame(960, 640).is_none());
}
