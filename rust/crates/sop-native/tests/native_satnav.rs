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
fn full_city_admits_both_long_directions_and_job_streets_with_actual_worker_bounds() {
    use native_route_interest::{Interest,Planner};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    let mut nav = navigation::Navigation::full_city(&index).unwrap();
    let from = [-4191.7086831193865, 2248.0276864637276];
    let route = Some(Interest{epoch:1, from, goal:[3500.,2200.]});
    let job = Some(Interest{epoch:1, from, goal:[-2904.9564909178066,4210.866940459093]});
    let mut legacy = Planner::new().unwrap();
    assert_eq!(legacy.reconcile(&coverage,route),Err(native_route_interest::Error::TileLimit));
    assert!(legacy.tiles().is_empty());
    let mut path = Planner::with_limit(nav.metadata_limit()).unwrap();
    let mut work = Planner::with_limit(nav.metadata_limit()).unwrap();
    path.reconcile(&coverage,route).unwrap();
    work.reconcile(&coverage,job).unwrap();
    let mut union = path.tiles().to_vec();
    for &tile in work.tiles() {
        if !union.contains(&tile) {union.push(tile);}
    }
    assert!(union.len()>128 && union.len()>path.tiles().len());
    nav.reconcile_metadata(index.clone(),1,work.tiles()).unwrap();
    let old = nav.metadata_status();
    let bytes = nav.drive.budget().usage().bytes;
    let guard = nav.drive.budget().reserve_memory(nav.drive.budget().limits().bytes - bytes - 1).unwrap();
    assert!(nav.reconcile_metadata(index.clone(),1,&union).is_err());
    assert_eq!(nav.metadata_status(),old);
    drop(guard);
    nav.reconcile_metadata(index.clone(),1,&union).unwrap();
    let mut count=0;
    while let Some(w) = nav.next_metadata_work().unwrap() {
        let raw = std::fs::read(root.join(w.path())).unwrap();
        let finished = w.prepare(raw);
        let result=nav.complete_metadata(finished).unwrap();
        assert_eq!(result,navigation::MetadataCompletion::Installed,"{:?}",nav.scripted_error());
        count+=1;
    }
    eprintln!("full-city corridor {} job {} combined {} installed {} budget {:?}",path.tiles().len(),work.tiles().len(),union.len(),count,nav.drive.budget().usage());
    assert_eq!(count,union.len());
    assert!(nav.metadata_ready());
    for destination in [route.unwrap().goal, job.unwrap().goal] {
        let reply = native_mission_route::query(&nav, &coverage,
            sop_core::routing::Driver{x:from[0],y:from[1],h:0.}, destination);
        let native_mission_route::Reply::Ready {way,..} = reply else {panic!("{reply:?}")};
        let actual = way.into_actual();
        eprintln!("destination {destination:?}, distance {} m, streets {}, turns {}, reached {}",
            actual.line().length(), actual.edges().len(), actual.turns().len(), actual.reached());
        assert!(actual.reached());
        assert!(!actual.turns().is_empty());
    }
    let mut map = native_navigation_map::State::default();
    let lang = sop_app::persistence::preferences::Lang::En;
    map.open(&index,&nav,from,None,false).unwrap();
    for level in 0..=11 {
        if level>0 { map.action(native_navigation_map::Action::ZoomOut).unwrap(); }
        for _ in 0..64 {
            map.update(1,&nav,&coverage,from,0.,960,640,1.,lang).unwrap();
            if map.status()["roads"]["ready"] == true { break; }
        }
        let picture=map.picture().unwrap();
        eprintln!("offline overview {level}: {} m, {} segments",picture.frame.half_height,picture.roads.segments.len());
        assert!(!picture.roads.segments.is_empty());
        if level == 11 {
            assert!(picture.roads.segments.iter().any(|s|picture.frame.road_centre[0]+f64::from(s.a[0])-from[0]>7500.));
            assert_eq!(map.status()["roads"]["known_tiles"],union.len());
            assert!(map.status()["roads"]["missing_tiles"].as_u64().unwrap()>0);
        }
    }
    let pixel=map.picture().unwrap().frame.pixel([-4119.27,2219.78]).unwrap();
    assert!(map.pointer(pixel,&coverage,&nav,lang).unwrap());
    assert!(map.action(native_navigation_map::Action::Confirm).unwrap().goal.is_some());
    map.reset();
    map.open(&index,&nav,from,None,false).unwrap();
    map.update(1,&nav,&coverage,from,0.,960,640,1.,lang).unwrap();
    // At zoom ~11 there is room beyond the indexed city for the padded margin.
    for _ in 0..7 { map.action(native_navigation_map::Action::ZoomOut).unwrap(); }
    for _ in 0..45 { map.action(native_navigation_map::Action::Right).unwrap(); }
    map.update(1,&nav,&coverage,from,0.,960,640,1.,lang).unwrap();
    let east=map.picture().unwrap().frame;
    assert!(east.centre[0]>index.size[0]-index.origin[0]);
    assert!(!map.pick_centre(&coverage,&nav,lang).unwrap());
    assert_eq!(map.note(),Some("outside"));
    for _ in 0..5 { map.action(native_navigation_map::Action::Right).unwrap(); }
    map.update(1,&nav,&coverage,from,0.,960,640,1.,lang).unwrap();
    let edge=map.picture().unwrap().frame;
    assert!((edge.centre[0]-east.centre[0]).abs()<1.);
    map.update(1,&nav,&coverage,from,0.,1920,1280,2.,lang).unwrap();
    let scaled=map.picture().unwrap().frame;
    assert!((scaled.half_height-edge.half_height).abs()<0.01);
    map.reset();
    nav.reconcile_metadata(index.clone(),1,work.tiles()).unwrap();
    assert!(nav.metadata_ready());
    assert_eq!(nav.metadata_status()["ready_tiles"].as_array().unwrap().len(),work.tiles().len());
}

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
    let tiles = || native_navigation_line::Tiles { at: &|_|unreachable!(), resident: &|_|unreachable!() };
    s.update(budget, 1, 1, 1, Some(&way), &Terrain, tiles()).unwrap();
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
    s.update(budget, 1, 1, 1, Some(&way), &Terrain, tiles()).unwrap();
    assert_eq!(s.geometry().unwrap().revision, revision);
    let map = s.minimap([10., 4.], 2., false).unwrap();
    let identity = (map.revision, map.segments.as_ptr(), map.offset);
    s.update(budget, 1, 1, 2, Some(&way), &Terrain, tiles()).unwrap();
    assert_ne!(s.geometry().unwrap().revision, revision);
    let joined = s.minimap([10., 4.], 3., true).unwrap();
    assert_eq!((joined.revision, joined.segments.as_ptr(), joined.offset), identity);
    assert_eq!(joined.station, 3.);
    assert!(joined.job);
    s.update(budget, 1, 2, 2, Some(&way), &Terrain, tiles()).unwrap();
    let new = s.minimap([10., 4.], 0., false).unwrap();
    assert_ne!(new.revision, identity.0);
    assert_eq!(new.offset, identity.2);
    s.update(budget, 1, 2, 2, None, &Terrain, tiles()).unwrap();
    assert!(s.minimap([10., 4.], 0., false).is_none());
    assert!(s.geometry().is_none());
    s.reset();
    assert_eq!(budget.usage().bytes, before);
}

#[test]
fn distant_ribbon_retains_absolute_samples_across_gaps_through_continuous_world_changes() {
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
            x > 41_000.
        }
        fn level_height(&self, _: f64, _: f64, _: i32) -> f64 {
            f64::NAN
        }
    }
    let mut graph = DriveGraph::default();
    let points: Vec<_> = (0..=10_500).map(|i| [4. * f64::from(i), 0.]).collect();
    let raw:RawStreetEdge=serde_json::from_value(serde_json::json!({"id":"a","u":"0","v":"1","pts":points,"hw":"residential","width":6,"lanes":2})).unwrap();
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
            [41999., 0.],
            SearchLimits::default(),
        )
        .unwrap()
        .unwrap(),
    );
    let budget = graph.budget();
    let mut state = native_navigation_line::State::default();
    use sop_world::streaming::TileId;
    let tiles = || native_navigation_line::Tiles {
        at: &|p| Some(TileId((p[0] / 250.).floor() as i32, 0)),
        resident: &|id| id.0 >= 164,
    };
    state.update(budget, 3, 5, 1, Some(&way), &Terrain, tiles()).unwrap();
    assert!(state.geometry().is_none());
    assert!(state.minimap([0., 0.], 0., false).unwrap().segments.len() > 8192);
    state.update(budget, 3, 5, 2, Some(&way), &Terrain, tiles()).unwrap();
    let revision = state.geometry().unwrap().revision;
    state.update(budget, 3, 5, 3, Some(&way), &Terrain, tiles()).unwrap();
    assert_ne!(revision, state.geometry().unwrap().revision);
    let g = state.geometry().unwrap();
    assert!(!g.indices.is_empty());
    assert!(g.vertices.first().unwrap().station > 41_000.);
    let last = g.vertices.last().unwrap();
    assert_eq!(last.station, 42_000.);
    assert_eq!(last.position[0], 41_999.);
    assert_eq!(last.position[1], (10. + 41999. * 0.01 + 0.25) as f32);
}
