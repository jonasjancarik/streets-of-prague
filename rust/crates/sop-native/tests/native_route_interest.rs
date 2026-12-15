#![allow(dead_code)] // Standalone leaf carrier; Main integration is Root-owned.
#[path = "../src/native_route_interest.rs"]
mod native_route_interest;
use native_route_interest::{Error, Interest, MAX_TILES, Planner};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles, TileId},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! { static ALLOCS: Cell<Option<usize>> = const { Cell::new(None) }; }
struct Count;
fn allocation() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNT: Count = Count;
fn map(cols: u32, rows: u32, hole: Option<TileId>) -> Coverage {
    let tiles: Vec<_> = (0..cols)
        .flat_map(|i| (0..rows).map(move |j| TileId(i32::try_from(i).unwrap(), i32::try_from(j).unwrap())))
        .filter(|t| Some(*t) != hole)
        .map(|t| vec![t.0, t.1, 0])
        .collect();
    let index = MapIndex::decode(
        &serde_json::to_vec(&serde_json::json!({
            "format":2,"area":"test","built":"test","size":[cols*250,rows*250],
            "origin":[0,0],"tile":250,"cols":cols,"rows":rows,"tiles":tiles,
            "terrain":{"n":2,"step":250,"unit":0.01}
        }))
        .unwrap(),
    )
    .unwrap();
    Coverage::new(&index)
}
fn route(from: [f64; 2], goal: [f64; 2]) -> Option<Interest> {
    Some(Interest {
        epoch: 7,
        from,
        goal,
    })
}

#[test]
fn pending_map_taps_within_one_tile_cover_the_exact_new_streets_once() {
    let coverage = map(20, 12, None);
    let mut p = Planner::new().unwrap();
    let from = [625., 625.];
    let a = [2501., 501.];
    let b = [2749., 749.];
    assert_eq!(coverage.at(a), coverage.at(b));
    let mut near = NearbyTiles::new(128).unwrap();
    coverage.around(b, 500., &mut near).unwrap();
    p.reconcile(&coverage, route(from, a)).unwrap();
    assert!(near.entries().iter().any(|(_, id)| !p.tiles().contains(id)));
    assert!(p.reconcile_goal(&coverage, route(from, b), true).unwrap());
    assert!(near.entries().iter().all(|(_, id)| p.tiles().contains(id)));
    let builds = p.status().rebuilds;
    assert!(!p.reconcile_goal(&coverage, route(from, b), true).unwrap());
    assert_eq!(p.status().rebuilds, builds);
    assert!(p.reconcile_goal(&coverage, route(from, a), true).unwrap());
    assert!(p.reconcile_goal(&coverage, route(from, b), true).unwrap());
}

#[test]
fn complete_segment_and_endpoint_candidates_in_stable_source_order() {
    let coverage = map(20, 12, None);
    let mut p = Planner::new().unwrap();
    let interest = route([625., 625.], [2625., 625.]);
    assert!(p.reconcile(&coverage, interest).unwrap());
    assert_eq!(p.epoch(), Some(7));
    assert_eq!(p.status().samples, 17);
    assert_eq!(p.status().queries, 17);
    let mut near = NearbyTiles::new(128).unwrap();
    let mut expected = Vec::new();
    for i in 0..=16 {
        coverage
            .around([625. + 125. * i as f64, 625.], 500., &mut near)
            .unwrap();
        for &(_, t) in near.entries() {
            if !expected.contains(&t) {
                expected.push(t);
            }
        }
    }
    assert_eq!(p.tiles(), expected);
    for point in [[625., 625.], [2625., 625.]] {
        coverage.around(point, 200., &mut near).unwrap();
        assert!(near.entries().iter().all(|(_, t)| p.tiles().contains(t)));
    }
    assert!(
        p.tiles().contains(&TileId(6, 2)),
        "middle graph metadata is wanted too"
    );
    let len = p.tiles().len();
    let mut reverse = interest.unwrap();
    std::mem::swap(&mut reverse.from, &mut reverse.goal);
    assert!(p.reconcile(&coverage, Some(reverse)).unwrap());
    assert_eq!(p.tiles().len(), len);
    assert_ne!(
        p.tiles(),
        expected,
        "first encounter order follows the actual segment"
    );
}

#[test]
fn unchanged_tile_key_does_no_query_or_allocation_and_epoch_still_updates() {
    let coverage = map(20, 12, None);
    let mut p = Planner::new().unwrap();
    p.reconcile(&coverage, route([625., 625.], [2625., 625.]))
        .unwrap();
    let before = p.status();
    ALLOCS.with(|v| v.set(Some(0)));
    let mut all_unchanged = true;
    for _ in 0..600 {
        all_unchanged &= !p
            .reconcile(&coverage, route([626., 626.], [2626., 626.]))
            .unwrap();
    }
    let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
    assert!(all_unchanged);
    assert_eq!(allocations, 0);
    assert_eq!(p.status().rebuilds, before.rebuilds);
    assert_eq!(p.status().queries, before.queries);
    assert_eq!(p.status().cpu_bytes, before.cpu_bytes);
    let mut next = route([625., 625.], [2625., 625.]).unwrap();
    next.epoch = 8;
    assert!(
        !p.reconcile(&coverage, Some(next)).unwrap(),
        "identical published slice"
    );
    assert_eq!(p.epoch(), Some(8));
    assert_eq!(p.status().rebuilds, before.rebuilds + 1);
    assert!(p.reconcile(&coverage, None).unwrap());
    assert!(!p.reconcile(&coverage, None).unwrap());
    assert_eq!(p.epoch(), None);
    assert!(p.tiles().is_empty());
}

#[test]
fn no_partial_or_stale_route_after_nonfinite_outside_or_missing_middle() {
    let coverage = map(10, 4, Some(TileId(4, 1)));
    let mut p = Planner::new().unwrap();
    for (interest, error) in [
        (route([10., 10.], [f64::NAN, 0.]), Error::NonFinite),
        (route([10., 10.], [-1., 0.]), Error::OutsideCoverage),
        (route([10., 375.], [2250., 375.]), Error::OutsideCoverage),
    ] {
        p.reconcile(&coverage, route([10., 10.], [10., 10.]))
            .unwrap();
        assert_eq!(p.reconcile(&coverage, interest), Err(error));
        assert!(p.tiles().is_empty());
        assert_eq!(p.epoch(), None);
        assert_eq!(p.status().error, Some(error));
        let before = p.status().rebuilds;
        assert_eq!(p.reconcile(&coverage, interest), Err(error));
        assert_eq!(
            p.status().rebuilds,
            before,
            "failed key must not rescan each frame"
        );
    }
    assert!(!p.reconcile(&coverage, None).unwrap());
    assert_eq!(p.status().error, None);
}

#[test]
fn full_overflow_refuses_and_zero_length_has_one_real_query() {
    let coverage = map(1000, 4, None);
    let mut p = Planner::new().unwrap();
    p.reconcile(&coverage, route([10., 10.], [10., 10.]))
        .unwrap();
    assert_eq!(p.status().samples, 1);
    assert_eq!(p.status().queries, 1);
    assert_eq!(
        p.reconcile(&coverage, route([10., 10.], [24000., 10.])),
        Err(Error::TileLimit)
    );
    assert!(p.tiles().is_empty());
    assert_eq!(
        p.reconcile(&coverage, route([10., 10.], [200000., 10.])),
        Err(Error::SampleLimit)
    );
    assert_eq!(p.status().queries, 0);
    assert!(p.tiles().len() <= MAX_TILES);
}

#[test]
#[ignore = "requires real read-only Praha index; run with SOP_ROUTE_INDEX"]
fn actual_praha_named_destination_corridor() {
    let path = std::env::var_os("SOP_ROUTE_INDEX").expect("SOP_ROUTE_INDEX");
    let index = MapIndex::decode(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(index.area, "praha");
    assert_eq!(index.tile, 250.);
    let projection = index.projection().unwrap();
    // Actual Source NAMED destinations in mission_places.rs: Vysehrad -> Letna.
    let from = projection.to_local(14.4200, 50.0650).unwrap();
    let goal = projection.to_local(14.4250, 50.0975).unwrap();
    let coverage = Coverage::new(&index);
    let mut p = Planner::new().unwrap();
    p.reconcile(&coverage, route(from, goal)).unwrap();
    assert!(p.tiles().len() > 25 && p.tiles().len() <= MAX_TILES);
    let mut near = NearbyTiles::new(128).unwrap();
    for point in [from, goal] {
        assert!(p.tiles().contains(&coverage.at(point).unwrap()));
        coverage.around(point, 200., &mut near).unwrap();
        assert!(near.entries().iter().all(|(_, t)| p.tiles().contains(t)));
    }
    eprintln!(
        "actual Praha corridor: from={from:?}, goal={goal:?}, status={:?}",
        p.status()
    );
}
