//! Actual-map ticket lifetime, independent of geometry/GPU qualification.
#[path = "../src/native_crowd_support.rs"]
mod support;

#[test]
fn actual_ujezd_scatter_support_preserves_indexed_tiles_and_bounds_known_absence() {
    use sop_core::network::{GraphBudget, GraphLimits};
    use sop_world::{
        MapIndex,
        streaming::{Budget, Cache, Coverage, Demand, TileId},
    };
    use std::{path::PathBuf, sync::Arc};
    let data = std::env::var_os("SOP_TEST_UJEZD_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")
        });
    let map = Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&map);
    // Last observed R49 support box: BOTH cells are actually indexed. This
    // was not necessarily the later fatal query, whose bounds were not logged.
    let bounds = [[-373.66, -505.39], [-336.62, -363.22]];
    assert_eq!(coverage.at(bounds[0]), Some(TileId(0, 0)));
    assert_eq!(coverage.at(bounds[1]), Some(TileId(1, 0)));
    assert_eq!(
        coverage.source_support(bounds).unwrap().collect::<Vec<_>>(),
        [TileId(0, 0),TileId(1, 0)]
    );
    let budget = GraphBudget::new(GraphLimits {
        bytes: 128 * 1024 * 1024,
        ..Default::default()
    });
    let mut pins = support::SupportPins::new(1, &map, &budget).unwrap();
    let mut cache = Cache::<u8>::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 1024,
        gpu_bytes: 1024,
    })
    .unwrap();
    assert!(
        !coverage
            .source_support(bounds)
            .unwrap()
            .all(|id| cache.playable(id)),
        "real missing indexed tile must hold"
    );
    pins.capture(&cache, &coverage, Some(bounds)).unwrap();
    assert!(pins.tickets().is_empty());
    cache
        .reconcile(coverage.source_support(bounds).unwrap().map(|tile| Demand {
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    let requests=cache.requests();
    assert_eq!(requests.iter().map(|t|t.tile).collect::<Vec<_>>(),[TileId(0,0),TileId(1,0)]);
    for request in &requests {
        assert!(cache.finish(*request, Ok((1, 1))));
        assert!(cache.coarse_ready(*request, 1));
    }
    pins.capture(&cache, &coverage, Some(bounds)).unwrap();
    assert_eq!(pins.tickets(), requests);
    assert!(
        coverage
            .source_support(bounds)
            .unwrap()
            .all(|id| cache.playable(id))
    );
    // Absence never changes indexed membership or certifies a floor/free cell.
    assert_eq!(coverage.at(bounds[0]), Some(TileId(0,0)));
    // True actual western extent is -608.45, inside indexed0_0 only.
    let boundary=[[-620.,-505.39],[-580.,-363.22]];
    assert_eq!(coverage.at(boundary[0]),None);
    assert_eq!(coverage.source_support(boundary).unwrap().collect::<Vec<_>>(),[TileId(0,0)]);
    pins.capture(&cache,&coverage,Some(boundary)).unwrap();
    assert_eq!(pins.tickets(),requests);
    assert_eq!(
        coverage
            .source_support([[-10000., -10000.], [-9990., -9990.]])
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        coverage
            .source_support([[-620., -550.], [-615., -540.]])
            .unwrap()
            .count(),
        0
    );
    assert!(
        coverage
            .source_support([[-1000., -1000.], [1000., 1000.]])
            .is_err()
    );
    assert!(coverage.source_support([[f64::NAN, 0.], [1., 1.]]).is_err());
    assert!(coverage.source_support([[1., 0.], [0., 1.]]).is_err());
    cache.reconcile([]).unwrap();
    assert!(pins.capture(&cache, &coverage, None).is_err());
}

#[test]
fn accepted_constructor_support_survives_candidate_until_fixed_handoff() {
    use sop_core::network::{GraphBudget, GraphLimits};
    use sop_world::{
        MapIndex,
        streaming::{Budget, Cache, Coverage, Demand, TileId},
    };
    use std::{path::PathBuf, sync::Arc};
    let data = std::env::var_os("SOP_TEST_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
        });
    let raw = std::fs::read(data.join("index.json")).unwrap();
    let map = Arc::new(MapIndex::decode(&raw).unwrap());
    let coverage = Coverage::new(&map);
    let budget = GraphBudget::new(GraphLimits {
        bytes: 128 * 1024 * 1024,
        ..Default::default()
    });
    let baseline = budget.usage().bytes;
    let mut pins = support::SupportPins::new(2, &map, &budget).unwrap();
    assert!(budget.usage().bytes > baseline);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 1024,
        gpu_bytes: 1024,
    })
    .unwrap();
    let home = TileId(52, 61);
    cache
        .reconcile([Demand {
            tile: home,
            required: true,
            priority: 0,
        }])
        .unwrap();
    let first = cache.requests()[0];
    assert!(cache.finish(first, Ok((1_u8, 1))));
    assert!(cache.coarse_ready(first, 1));
    pins.add(first).unwrap();
    // Two actual consecutive support tiles from the failed cold IO trace.
    // The old one-rectangle policy repeatedly retired/rebuilt these Worlds.
    let regions = [
        [[-4201.13, 2083.32], [-4163.89, 2223.63]],
        [[-4340., 2240.], [-4330., 2250.]],
    ];
    for region in regions {
        let lo = coverage.at(region[0]).unwrap();
        let hi = coverage.at(region[1]).unwrap();
        let mut demand: Vec<_> = pins
            .tickets()
            .iter()
            .map(|t| Demand {
                tile: t.tile,
                required: true,
                priority: 0,
            })
            .collect();
        for i in lo.0..=hi.0 {
            for j in lo.1..=hi.1 {
                demand.push(Demand {
                    tile: TileId(i, j),
                    required: true,
                    priority: 0,
                });
            }
        }
        assert!(cache.reconcile(demand).unwrap().is_empty());
        for t in cache.requests() {
            assert!(cache.finish(t, Ok((1, 1))));
            assert!(cache.coarse_ready(t, 1));
        }
        pins.capture(&cache, &coverage, Some(region)).unwrap();
    }
    assert_eq!(pins.tickets().len(), 3);
    let mut accepted = pins.tickets().to_vec();
    assert!(!pins.completed(2));
    // Constructor completion -> candidate initial scatter keeps the same bank.
    pins.capture(&cache, &coverage, Some(regions[0])).unwrap();
    assert_eq!(pins.tickets(), accepted);
    assert!(cache.requests().is_empty());
    // R44 accepted support was not evicted: a checked same-source R1 upgrade
    // replaced its full ticket. Only that cache's completed publication can
    // hand the owner over; readiness alone and equal ticket numbers cannot.
    let cancelled = cache.begin_replacement(first, 0).unwrap();
    assert!(pins.follow_published(&cache, &cancelled).is_err());
    assert!(cache.cancel_replacement(&cancelled));
    assert!(pins.follow_published(&cache, &cancelled).is_err());
    assert_eq!(pins.tickets(), accepted);
    let replacement = cache.begin_replacement(first, 0).unwrap();
    assert!(pins.follow_published(&cache, &replacement).is_err());
    assert_eq!(pins.tickets(), accepted);
    cache
        .prepare_replacement(&replacement, 1, 1)
        .unwrap()
        .publish(2);
    assert!(pins.capture(&cache, &coverage, None).is_err());
    let foreign = Cache::<u8>::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 1024,
        gpu_bytes: 1024,
    })
    .unwrap();
    assert!(pins.follow_published(&foreign, &replacement).is_err());
    assert_eq!(pins.tickets(), accepted);
    pins.follow_published(&cache, &replacement).unwrap();
    pins.follow_published(&cache, &replacement).unwrap(); // idempotent consumption
    *accepted.iter_mut().find(|t| **t == first).unwrap() = replacement.next();
    pins.capture(&cache, &coverage, Some(regions[0])).unwrap();
    assert_eq!(pins.tickets(), accepted);
    assert!(cache.requests().is_empty());
    assert!(!pins.matches(1, &map));
    assert!(!pins.matches(2, &Arc::new(MapIndex::decode(&raw).unwrap())));
    pins.publish(2).unwrap();
    assert!(pins.published());
    assert!(pins.publish(2).is_err());
    pins.capture(&cache, &coverage, None).unwrap();
    assert!(pins.completed(2));
    assert!(!pins.completed(3));
    for t in &accepted {
        assert!(cache.playable(t.tile));
        assert_eq!(cache.resident(t.tile).unwrap().ticket, *t);
    }
    // The live host releases only after its complete positive fixed credit.
    println!(
        "support_owner={} charge={} transfer={} tickets={:?}",
        std::mem::size_of::<support::SupportPins>(),
        budget.usage().bytes - baseline,
        std::mem::size_of::<Option<sop_world::streaming::Replacement>>(),
        accepted
    );
    cache.reconcile([]).unwrap();
    assert!(pins.capture(&cache, &coverage, None).is_err());
    assert!(pins.follow_published(&cache, &replacement).is_err());
    drop(pins);
    assert_eq!(budget.usage().bytes, baseline);
}

#[test]
fn completed_constructor_warmth_is_recency_bounded_evictable_and_never_requeues_stale_pages() {
    use sop_core::network::{GraphBudget, GraphLimits};
    use sop_world::{MapIndex, streaming::{Budget,Cache,Coverage,Demand,TileId}};
    use std::{path::PathBuf,sync::Arc};
    let data=std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let map=Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let coverage=Coverage::new(&map);
    let graph=GraphBudget::new(GraphLimits{bytes:128*1024*1024,..Default::default()});
    let mut warm=support::SupportPins::new(1,&map,&graph).unwrap();
    let mut cache=Cache::<u8>::new(Budget{tiles:3,jobs:3,cpu_bytes:1000,gpu_bytes:1000}).unwrap();
    cache.reconcile((0..3).map(|i|Demand{tile:TileId(i,0),priority:0,required:true})).unwrap();
    let tickets=cache.requests();
    for t in &tickets { assert!(cache.finish(*t,Ok((1,100))));assert!(cache.coarse_ready(*t,100)); }
    warm.capture_warm(&cache,&coverage,[[-373.66,-505.39],[-336.62,-363.22]]).unwrap();
    warm.capture_warm(&cache,&coverage,[[-400.,-480.],[-390.,-470.]]).unwrap();
    assert_eq!(warm.tickets().iter().map(|t|t.tile).collect::<Vec<_>>(),[TileId(1,0),TileId(0,0)]);
    let strict=Demand{tile:TileId(2,0),priority:0,required:true};
    let mut demand=vec![strict];
    support::append_warm(&cache,warm.tickets().iter().copied(),&mut demand,800,500);
    assert_eq!(demand.len(),2);assert!(demand[0].required);assert!(!demand[1].required);assert_eq!(demand[1].tile,TileId(0,0));
    // Real other work is already charged, in addition to the future-cook reserve.
    let permit=cache.reserve_temporary_cpu(200).unwrap();
    let mut busy=vec![strict];support::append_warm(&cache,warm.tickets().iter().copied(),&mut busy,800,500);assert_eq!(busy.len(),1);drop(permit);
    let retired=cache.reconcile(demand).unwrap();assert_eq!(retired,[tickets[1]]);
    let mut missing=vec![strict];support::append_warm(&cache,[tickets[1]].into_iter(),&mut missing,0,0);assert_eq!(missing.len(),1,"warm-only retirement must not requeue old work");
    warm.retain_current(&cache);assert_eq!(warm.tickets(),[tickets[0]]);
    cache.reconcile([strict,Demand{tile:TileId(0,0),priority:1,required:false},Demand{tile:TileId(1,0),priority:2,required:false}]).unwrap();
    let next=cache.requests();assert_eq!(next.len(),1);assert_ne!(next[0],tickets[1]);assert!(cache.finish(next[0],Ok((1,100))));assert!(cache.coarse_ready(next[0],100));
    warm.capture_warm(&cache,&coverage,[[-350.,-480.],[-340.,-470.]]).unwrap();assert_eq!(warm.tickets().last(),Some(&next[0]));
    let mut gpu=vec![strict];support::append_warm(&cache,warm.tickets().iter().copied(),&mut gpu,0,900);assert_eq!(gpu.len(),1,"actual GPU reserve is independent of CPU spare room");
    assert!(cache.resident(TileId(2,0)).unwrap().required());warm.clear();assert!(warm.tickets().is_empty());
}
