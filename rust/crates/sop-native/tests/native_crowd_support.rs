//! Actual-map ticket lifetime, independent of geometry/GPU qualification.
#[path = "../src/native_crowd_support.rs"]
mod support;

#[test]
fn completed_parking_constructor_view_retires_once_before_new_scatter_pins(){
    use sop_core::{network::{GraphBudget,GraphLimits},random::SessionRandom};
    use sop_world::{MapIndex,streaming::{Budget,Cache,Coverage,Demand,TileId}};
    use std::{path::PathBuf,sync::Arc};
    let data=std::env::var_os("SOP_TEST_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let raw=std::fs::read(data.join("index.json")).unwrap();let map=Arc::new(MapIndex::decode(&raw).unwrap());let foreign=Arc::new(MapIndex::decode(&raw).unwrap());
    let coverage=Coverage::new(&map);let budget=GraphBudget::new(GraphLimits{bytes:128*1024*1024,..Default::default()});
    let mut pins=support::SupportPins::new(1,&map,&budget).unwrap();let paid=budget.usage().bytes;
    let mut cache=Cache::<u8>::new(Budget{tiles:49,jobs:2,cpu_bytes:4096,gpu_bytes:4096}).unwrap();
    let homes=[TileId(51,61),TileId(52,61)];
    cache.reconcile(homes.map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
    let tickets=cache.requests();for t in &tickets{assert!(cache.finish(*t,Ok((1,1))));}
    pins.capture_cohort(&cache,&homes).unwrap();let original=pins.tickets().to_vec();
    let claimed:Vec<_>=tickets.iter().copied().map(Some).collect();
    let current=|t|support::claimed_source_home(&cache,&claimed,t,|p|*p==1);
    assert!(!support::parking_constructor_inputs_ready(true,tickets.iter().copied(),|_|panic!("unfinished parking must not inspect/publish")));
    assert_eq!(pins.tickets(),original,"unfinished constructors retain exact immutable membership");
    assert!(!support::claimed_source_home(&cache,&[],tickets[0],|_|true));
    assert!(!support::claimed_source_home(&cache,&claimed,tickets[0],|_|false),"foreign Source payload rejected");
    let wrong=sop_world::streaming::Ticket{generation:tickets[0].generation+1,..tickets[0]};
    assert!(!support::claimed_source_home(&cache,&claimed,wrong,|_|true));
    assert!(!support::parking_constructor_inputs_ready(false,[wrong].into_iter(),current));
    assert!(pins.release_constructor_membership(&cache,&foreign,1).is_err());
    assert!(pins.release_constructor_membership(&cache,&map,2).is_err());
    assert_eq!(pins.tickets(),original);
    assert!(support::parking_constructor_inputs_ready(false,tickets.iter().copied(),current));
    let mut random=SessionRandom::default();for _ in 0..31{random.draw();}let mut reference=random;
    pins.release_constructor_membership(&cache,&map,1).unwrap();
    assert!(pins.tickets().is_empty());assert_eq!(budget.usage().bytes,paid);assert_eq!(cache.counts().collision_ready,2,"real parking homes stay current");
    assert_eq!(random.draws(),reference.draws());assert_eq!(random.draw().to_bits(),reference.draw().to_bits(),"handoff consumes no Source draws");
    let region=[[-4069.42,2885.24],[-4014.46,2949.39]];
    let mut demand:Vec<_>=homes.into_iter().map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false}).collect();
    coverage.require_source_support(&mut demand,region).unwrap();cache.reconcile(demand).unwrap();
    loop{let requests=cache.requests();if requests.is_empty(){break;}for t in requests{assert!(cache.finish(t,Ok((1,1))));}}
    pins.capture(&cache,&coverage,Some(region)).unwrap();let scatter=pins.tickets().to_vec();assert_eq!(scatter.len(),4);
    // App uses ready&&was_constructing, so later already-complete polls do NOT
    // call release again; repeated accepted-region observations retain all pins.
    pins.capture(&cache,&coverage,Some(region)).unwrap();assert_eq!(pins.tickets(),scatter);
    assert_eq!(budget.usage().bytes,paid);
    cache.reconcile([]).unwrap();assert!(pins.release_constructor_membership(&cache,&map,1).is_err());assert_eq!(pins.tickets(),scatter);
}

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
        [TileId(0, 0), TileId(1, 0)]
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
        .reconcile(coverage.source_support(bounds).unwrap().map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    let requests = cache.requests();
    assert_eq!(
        requests.iter().map(|t| t.tile).collect::<Vec<_>>(),
        [TileId(0, 0), TileId(1, 0)]
    );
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
    assert_eq!(coverage.at(bounds[0]), Some(TileId(0, 0)));
    // True actual western extent is -608.45, inside indexed0_0 only.
    let boundary = [[-620., -505.39], [-580., -363.22]];
    assert_eq!(coverage.at(boundary[0]), None);
    assert_eq!(
        coverage
            .source_support(boundary)
            .unwrap()
            .collect::<Vec<_>>(),
        [TileId(0, 0)]
    );
    pins.capture(&cache, &coverage, Some(boundary)).unwrap();
    assert_eq!(pins.tickets(), requests);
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
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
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
            .map(|t| Demand { cpu_required: false, gpu_requested: true,
                tile: t.tile,
                required: true,
                priority: 0,
            })
            .collect();
        for i in lo.0..=hi.0 {
            for j in lo.1..=hi.1 {
                demand.push(Demand { cpu_required: false, gpu_requested: true,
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
    // Real constructor/initial-scatter support keeps the SAME authenticated
    // CPU tickets even when an out-of-view GPU page is retired.
    cache.reconcile(accepted.iter().map(|t| Demand {
        tile:t.tile, priority:0, required:false, cpu_required:true, gpu_requested:false,
    })).unwrap();
    let retired_gpu=cache.retire_render(accepted[0]).unwrap();
    assert!(!cache.playable(accepted[0].tile));
    assert!(pins.capture(&cache,&coverage,None).is_ok());
    assert_eq!(pins.tickets(),accepted);
    assert!(cache.resident(accepted[0].tile).unwrap().payload.is_some());
    drop(retired_gpu); // stands for the host's actual Queue acknowledgement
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
fn accepted_constructor_cohort_is_frozen_unknown_solid_and_never_promises_a_floor() {
    use sop_core::{
        network::{GraphBudget, GraphLimits},
        play::Ground,
    };
    use sop_world::{
        MapIndex,
        streaming::{Budget, Cache, Coverage, Demand, TileId},
    };
    use std::{path::PathBuf, sync::Arc};
    struct Grid;
    impl Ground for Grid {
        fn height(&self, _: f64, _: f64) -> f64 {
            77.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn road_at(&self, _: f64, _: f64) -> Option<bool> {
            panic!("Source attaches road after constructors")
        }
    }
    let data = std::env::var_os("SOP_TEST_UJEZD_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")
        });
    let map = Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&map);
    let budget = GraphBudget::new(GraphLimits {
        bytes: 128 * 1024 * 1024,
        ..Default::default()
    });
    let mut cohort = support::SupportPins::new(1, &map, &budget).unwrap();
    let paid = budget.usage().bytes;
    let mut cache = Cache::<u8>::new(Budget {
        tiles: 3,
        jobs: 2,
        cpu_bytes: 1000,
        gpu_bytes: 1000,
    })
    .unwrap();
    cache
        .reconcile((0..2).map(|i| Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(i, 0),
            priority: 0,
            required: true,
        }))
        .unwrap();
    let tickets = cache.requests();
    assert!(cache.finish(tickets[0], Ok((1, 100))));
    assert!(cache.coarse_ready(tickets[0], 100));
    let homes=[tickets[0].tile];
    assert!(cohort.capture_cohort(&cache,&[tickets[0].tile,tickets[1].tile]).is_err());
    assert!(cohort.capture_cohort(&cache,&[tickets[0].tile,tickets[0].tile]).is_err());
    assert!(cohort.tickets().is_empty());
    cohort.capture_cohort(&cache,&homes).unwrap();
    assert_eq!(cohort.tickets(), [tickets[0]]);
    assert!(cohort.capture_cohort(&cache,&homes).is_err());
    // Later unrelated completion cannot expand this already chosen Source view.
    assert!(cache.finish(tickets[1], Ok((1, 100))));
    assert!(cache.coarse_ready(tickets[1], 100));
    let grid = cohort.constructor_ground(&cache, &coverage, &Grid).unwrap();
    assert_eq!(grid.base_cell(-400., -480.), 0);
    assert_eq!(grid.base_cell(-350., -480.), 255);
    assert_eq!(grid.base_cell(-1e7, -1e7), 255);
    assert_eq!(grid.road_at(-400., -480.), None);
    assert!(
        grid.height(-400., -480.).is_nan(),
        "logical constructors have no playable floor"
    );
    assert!(cache.requests().is_empty());
    assert_eq!(
        budget.usage().bytes,
        paid,
        "membership uses prepaid storage"
    );
    cache.reset_render();
    assert!(!cache.playable(tickets[0].tile));
    assert_eq!(
        cohort
            .constructor_ground(&cache, &coverage, &Grid)
            .unwrap()
            .base_cell(-400., -480.),
        0,
        "GPU reupload cannot change constructor query data"
    );
    // Only the actual cohort is required; unrelated resident retirement is safe.
    cache
        .reconcile(cohort.tickets().iter().map(|t| Demand { cpu_required: false, gpu_requested: true,
            tile: t.tile,
            priority: 0,
            required: true,
        }))
        .unwrap();
    assert!(cohort.constructor_ground(&cache, &coverage, &Grid).is_ok());
    cache.reconcile([]).unwrap();
    assert!(cohort.constructor_ground(&cache, &coverage, &Grid).is_err());
    cohort.clear();assert!(cohort.tickets().is_empty());assert_eq!(budget.usage().bytes,paid);
}

#[test]
fn scatter_keeps_traffic_and_boundary_floors_but_releases_spent_edge_probes() -> anyhow::Result<()> {
    use sop_core::network::{GraphBudget, GraphLimits};
    use sop_world::{MapIndex, streaming::{Budget, Cache, Coverage, Demand, TileId}};
    use std::{path::PathBuf, sync::Arc};
    let data = std::env::var_os("SOP_TEST_DATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let map = Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json"))?)?);
    let coverage = Coverage::new(&map);
    let budget = GraphBudget::new(GraphLimits { bytes: 128 * 1024 * 1024, ..Default::default() });
    let mut pins = support::SupportPins::new(2, &map, &budget)?;
    let paid = budget.usage().bytes;
    // R467 inspector startup. Reproduce the full ticket pressure, using a
    // controlled set of poses and a real four-tile support boundary.
    let tiles = [
        (52,67),(53,67),(52,65),(52,66),(53,66),(54,66),(54,67),(53,65),(51,65),
        (51,64),(52,64),(55,66),(56,66),(52,68),(54,62),(54,63),(55,62),(55,63),
        (54,65),(55,65),(51,66),(53,64),(52,63),(53,68),(56,65),(50,67),(51,67),
        (54,64),(55,67),(55,64),(54,68),(53,63),(50,65),(54,61),(55,61),(54,69),
        (55,68),(55,69),(56,68),(56,69),(51,68),(50,63),(51,63),(50,64),(56,67),
        (52,69),(53,69),(56,64),(57,64),
    ].map(|(i,j)| TileId(i,j));
    let mut cache = Cache::new(Budget {tiles:49,jobs:2,cpu_bytes:1024,gpu_bytes:1024})?;
    let row = |tile| Demand { tile, required:false, cpu_required:true, gpu_requested:false, priority:0 };
    cache.reconcile(tiles.map(row))?;
    loop {
        let requests = cache.requests();
        if requests.is_empty(){ break; }
        for t in requests { assert!(cache.finish(t,Ok((1_u8,1)))); }
    }
    let tickets = tiles.map(|t| cache.resident(t).unwrap().ticket);
    pins.add(tickets[0])?;
    pins.begin_scatter();
    for &ticket in &tickets[1..45] { pins.add(ticket)?; }
    pins.begin_scatter(); // next partial publication cannot extend Traffic
    let before = pins.tickets().to_vec();
    let corner = [55.*map.tile-map.origin[0]+1.,63.*map.tile-map.origin[1]-1.];
    assert!(pins.finish_scatter_batch(&cache,&coverage,[corner,[f64::NAN,0.]].into_iter()).is_err());
    assert_eq!(pins.tickets(),before);
    pins.finish_scatter_batch(&cache,&coverage,[corner].into_iter())?;
    assert_eq!(pins.tickets(), &[tickets[0],tickets[14],tickets[15],tickets[16],tickets[17]]);
    let mut required: Vec<_> = pins.tickets().iter().chain(&tickets[45..]).map(|t|row(t.tile)).collect();
    coverage.require_source_support(&mut required,[[-4186.66,2664.61],[-4132.53,2804.6]])?;
    cache.reconcile(required)?;
    assert!(cache.requests().iter().any(|t| t.tile == TileId(52,62)));
    pins.capture(&cache,&coverage,None)?;
    pins.publish(2)?;
    assert!(pins.finish_scatter_batch(&cache,&coverage,std::iter::empty()).is_err());
    assert_eq!(pins.tickets().len(),5);
    assert_eq!(budget.usage().bytes,paid);
    Ok(())
}
