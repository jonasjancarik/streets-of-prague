#![allow(dead_code)]
#[path = "../src/native_minimap.rs"]
mod native_minimap;
#[path = "../src/native_mission_route.rs"]
mod native_mission_route;
#[path = "../src/native_mission_walk.rs"]
mod native_mission_walk;
#[path = "../src/native_navigation_line.rs"]
mod native_navigation_line;
#[path = "../src/native_map_search.rs"]
mod native_map_search;
#[path = "../src/native_navigation_map.rs"]
mod native_navigation_map;
#[path = "../src/native_route_interest.rs"]
mod native_route_interest;
#[path = "../src/native_satnav.rs"]
mod native_satnav;
#[path = "../src/navigation.rs"]
mod navigation;
use sop_world::{
    MapIndex,
    streaming::Coverage,
};
use std::{path::Path, sync::Arc};

#[test]
fn actual_praha_map_pending_then_named_pick_and_same_domain_load() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let bytes = std::fs::read(root.join("index.json")).unwrap();
    let index = Arc::new(MapIndex::decode(&bytes).unwrap());
    let coverage = Coverage::new(&index);
    let mut nav = navigation::Navigation::default();
    let base = nav.drive.budget().usage().bytes;
    let blocked = nav
        .drive
        .budget()
        .reserve_memory(nav.drive.budget().limits().bytes - base - 4 * 1024 * 1024 + 1)
        .unwrap();
    let mut refused = native_navigation_map::State::default();
    assert!(
        refused
            .open(&index, &nav, [-4191., 2248.], None, false)
            .is_err()
    );
    assert!(!refused.active());
    drop(blocked);
    assert_eq!(nav.drive.budget().usage().bytes, base);
    let mut map = native_navigation_map::State::default();
    let me = [-4191.7086831193865, 2248.0276864637276];
    let goal = [-4119.27, 2219.78];
    map.open(&index, &nav, me, None, false).unwrap();
    map.update(
        1,
        &nav,
        &coverage,
        me,
        0.,
        960,
        640,
        1.,
        sop_app::persistence::preferences::Lang::En,
    )
    .unwrap();
    let frame = map.picture().unwrap().frame;
    let pixel = frame.pixel(goal).unwrap();
    assert!(
        !map.pointer(
            pixel,
            &coverage,
            &nav,
            sop_app::persistence::preferences::Lang::En
        )
        .unwrap()
    );
    assert_eq!(map.status()["note"], "loading");
    assert!(
        !map.action(native_navigation_map::Action::Confirm)
            .unwrap()
            .closed
    );
    // Use the same corridor as the city host. The map's pick radius
    // depends on CSS scale, so a fixed 35 m ring can miss a required tile.
    let mut planner = native_route_interest::Planner::new().unwrap();
    planner.reconcile_goal(&coverage, Some(native_route_interest::Interest {
        epoch: 1, from: me, goal: map.interest().unwrap(),
    }), true).unwrap();
    nav.reconcile_metadata(index.clone(), 1, planner.tiles()).unwrap();
    while let Some(w) = nav.next_metadata_work().unwrap() {
        let raw = std::fs::read(root.join(w.path())).unwrap();
        nav.complete_metadata(w.prepare(raw)).unwrap();
    }
    assert!(nav.metadata_ready());
    map.update(
        1,
        &nav,
        &coverage,
        me,
        0.,
        960,
        640,
        1.,
        sop_app::persistence::preferences::Lang::En,
    )
    .unwrap();
    let out = map.action(native_navigation_map::Action::Confirm).unwrap();
    assert!(out.closed);
    let chosen = out.goal.unwrap();
    assert!((chosen.point()[0] - goal[0]).hypot(chosen.point()[1] - goal[1]) < 1e-8);
    assert_eq!(chosen.name(), "Petřínská");
    let mut state = native_satnav::State::default();
    state.pick(&index, &nav, chosen).unwrap();
    let equivalent = Arc::new(MapIndex::decode(&bytes).unwrap());
    state.rebind(&equivalent);
    assert!(state.goal().is_some());
    assert_eq!(state.status()["retained_header_bytes"], 8192);
    state.rebind(&index);
    assert!(
        state.goal().is_some(),
        "consecutive successful loads preserve actual coordinate-domain proof"
    );
    let mut changed = MapIndex::decode(&bytes).unwrap();
    changed.origin[0] += 1.;
    state.rebind(&Arc::new(changed));
    assert!(
        state.goal().is_none(),
        "foreign local coordinates cannot retain a destination"
    );
    let before_reset = nav.drive.budget().usage().bytes;
    map.reset();
    assert_eq!(
        nav.drive.budget().usage().bytes,
        before_reset - 4 * 1024 * 1024
    );
    drop(state);
    nav.reconcile_metadata(index, 1, &[]).unwrap();
}
#[test]
fn route_uses_actual_level_height_and_never_joins_unready_gap() {
    use sop_core::{
        network::{DriveGraph, RawStreetEdge},
        play::Ground,
        routing::{Driver, SearchLimits, find_way},
        satnav::Way,
    };
    struct Terrain;
    impl Ground for Terrain {
        fn height(&self, x: f64, _: f64) -> f64 {
            10. + x * 0.01
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn ready(&self, x: f64, _: f64) -> bool {
            !(40. ..=60.).contains(&x)
        }
        fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
            assert_eq!(l, 0);
            self.height(x, y)
        }
    }
    let mut graph = DriveGraph::default();
    let raw:RawStreetEdge=serde_json::from_value(serde_json::json!({"id":"a","u":"0","v":"1","pts":[[0.,0.],[150.,0.]],"hw":"residential","width":6,"lanes":2})).unwrap();
    let _batch = graph.add_batch(vec![raw]).unwrap();
    let way = Way::Drive(
        find_way(
            &graph,
            &mut |_, _| graph.edges().to_vec(),
            Driver {
                x: 0.,
                y: 0.,
                h: 0.,
            },
            [140., 0.],
            SearchLimits::default(),
        )
        .unwrap()
        .unwrap(),
    );
    let budget = graph.budget();
    let before = budget.usage().bytes;
    let mut s = native_navigation_line::State::default();
    s.update(budget, 1, 1, 1, Some(&way), &Terrain).unwrap();
    let g = s.geometry().unwrap();
    assert!(s.status()["unready_samples"].as_u64().unwrap() > 0);
    for tri in g.indices.as_chunks::<3>().0 {
        let lo = tri
            .iter()
            .map(|i| g.vertices[*i as usize].position[0])
            .fold(f32::INFINITY, f32::min);
        let hi = tri
            .iter()
            .map(|i| g.vertices[*i as usize].position[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(!(lo < 40. && hi > 60.));
    }
    let revision = g.revision;
    s.update(budget, 1, 1, 1, Some(&way), &Terrain).unwrap();
    assert_eq!(s.geometry().unwrap().revision, revision);
    let map = s.minimap([10., 4.], 2., false).unwrap();
    let identity = (map.revision, map.segments.as_ptr(), map.offset);
    s.update(budget, 1, 1, 2, Some(&way), &Terrain).unwrap();
    assert_ne!(s.geometry().unwrap().revision, revision);
    let joined = s.minimap([10., 4.], 3., true).unwrap();
    assert_eq!((joined.revision, joined.segments.as_ptr(), joined.offset), identity);
    assert_eq!(joined.station, 3.);
    assert!(joined.job);
    s.update(budget, 1, 2, 2, Some(&way), &Terrain).unwrap();
    let new = s.minimap([10., 4.], 0., false).unwrap();
    assert_ne!(new.revision, identity.0);
    assert_eq!(new.offset, identity.2);
    s.update(budget, 1, 2, 2, None, &Terrain).unwrap();
    assert!(s.minimap([10., 4.], 0., false).is_none());
    assert!(s.geometry().is_none());
    s.reset();
    assert_eq!(budget.usage().bytes, before);
}
