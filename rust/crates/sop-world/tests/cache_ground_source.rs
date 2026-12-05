//! One coupled actual-data check for the browser Source streaming profile.
use sop_core::{
    driving::Controls,
    play::{Game, Ground},
};
use sop_world::{
    AssetSource, MapIndex,
    cache_ground::CacheGround,
    streaming::{Budget, Cache, Coverage, Demand, TileId},
    tile_job::{PreparedTile, TileBytes, physics_budget::WorkerBudget},
};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual disk fixture"),
    }
}
#[test]
#[ignore = "requires SOP_SOURCE_DATA pointing at genuine public/data/ujezd_now"]
fn actual_source_three_tile_ground_ticket_retirement_and_gameplay() {
    let files = Files(PathBuf::from(
        std::env::var("SOP_SOURCE_DATA").expect("explicit actual Source data directory"),
    ));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    assert!(coverage.matches_index(&index));
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::<PreparedTile>::new(Budget {
        tiles: 9,
        jobs: 1,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    let ids = [TileId(2, 1), TileId(2, 2), TileId(1, 1)];
    let demands = || {
        ids.map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        })
    };
    cache.reconcile(demands()).unwrap();
    let shared = cache
        .reserve_temporary_cpu(
            index.retained_bytes().unwrap()
                + coverage.retained_bytes_bound()
                + sources.retained_bytes(),
        )
        .unwrap();
    assert!(
        !CacheGround {
            cache: &cache,
            index: &index,
            coverage: &coverage
        }
        .ready(2.7, -184.)
    );
    let mut tickets = Vec::new();
    for _ in ids {
        let cold = cache
            .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
            .unwrap();
        let ticket = cache.requests()[0];
        let p = ready(TileBytes::fetch(&files, &index, ticket.tile))
            .unwrap()
            .with_source_ground()
            .with_worker_budget(WorkerBudget::Maximum)
            .build_with_sources(index.clone(), Some(sources.clone()))
            .unwrap();
        let bytes = p.cpu_budget_bytes;
        assert!(cache.finish_prepared(ticket, Ok((p, bytes)), cold));
        assert!(
            !cache.playable(ticket.tile),
            "collision-only is not a complete visible floor"
        );
        // CPU-only acknowledgement models the host's COMPLETE page commit;
        // this fixture neither allocates a GPU nor claims appearance evidence.
        let collision_before=cache.counts().collision_ready;
        let pending_before=cache.residents().filter(|r|r.readiness==sop_world::streaming::Readiness::Collision).count();
        assert!(cache.coarse_ready(ticket, 0));
        // Aggregate CPU collision readiness survives successful GPU commit.
        // An upload/recovery progress guard must use the exact pending stage.
        assert_eq!(cache.counts().collision_ready,collision_before);
        assert_eq!(cache.residents().filter(|r|r.readiness==sop_world::streaming::Readiness::Collision).count()+1,pending_before);
        tickets.push(ticket);
    }
    let g = CacheGround {
        cache: &cache,
        index: &index,
        coverage: &coverage,
    };
    assert!(g.ready_region([[-1., -60.], [3., -52.]]));
    for p in [
        [2.7, -184.],
        [0., -56.13],
        [0., -56.11],
        [-108.46, -180.],
        [-108.44, -180.],
    ] {
        let id = coverage.at(p).unwrap();
        let w = &cache.resident(id).unwrap().payload.as_ref().unwrap().world;
        assert_eq!(g.height(p[0], p[1]), w.height(p[0], p[1]));
        assert_eq!(g.cell_at(p[0], p[1], 0, 0.), w.cell_at(p[0], p[1], 0, 0.));
        assert!(g.revision(p[0], p[1]) > 0);
    }
    assert!(!g.ready(-609., -184.));
    assert!(g.solid(-609., -184.));
    assert_eq!(g.base_cell(-609., -184.), 255);
    assert!(g.height(-609., -184.).is_nan());
    let mut game = Game::default();
    game.refresh_support(&g);
    for _ in 0..84 {
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(game.distance_walked > 1.);
    for _ in 0..20 {
        game.tick(&g, Controls::default(), 1. / 60.);
    }
    assert!(
        game.interact(&g),
        "actual ordinary walk reaches the genuine Hatch"
    );
    for _ in 0..180 {
        game.tick(&g, Controls::default(), 1. / 60.);
    }
    assert!(game.driving);
    for _ in 0..120 {
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 0.4,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(game.distance_driven > 1.);
    for _ in 0..2400 {
        if game.car.y > -45. {
            break;
        }
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 0.4,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    println!(
        "ordinary north drive x={} y={} h={} distance={} collisions={}",
        game.car.x, game.car.y, game.car.h, game.distance_driven, game.collisions
    );
    assert!(
        game.car.y > -45.,
        "actual ordinary car crossed Source 2_1/2_2 boundary"
    );
    // Missing indexed owner never becomes a default clear/zero floor; exact
    // current tickets and map identity remain mandatory after retirement.
    let old = tickets
        .iter()
        .find(|t| t.tile == TileId(2, 1))
        .copied()
        .unwrap();
    let retired = cache
        .reconcile(demands().into_iter().filter(|d| d.tile != old.tile))
        .unwrap();
    assert_eq!(retired, [old]);
    let g = CacheGround {
        cache: &cache,
        index: &index,
        coverage: &coverage,
    };
    assert!(!g.ready(2.7, -184.));
    assert_eq!(g.cell_at(2.7, -184., 0, 0.), 255);
    assert!(g.height(2.7, -184.).is_nan());
    assert!(g.ready(0., -52.));
    let foreign = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    assert!(
        !CacheGround {
            cache: &cache,
            index: &foreign,
            coverage: &coverage
        }
        .ready(0., -52.)
    );
    cache.reconcile(demands()).unwrap();
    let cold = cache
        .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
        .unwrap();
    let pending = cache.requests()[0];
    assert_ne!(pending, old);
    cache.reconcile([]).unwrap();
    assert!(!cache.finish_prepared(
        pending,
        Err(anyhow::anyhow!("cancelled actual source")),
        cold
    ));
    assert_eq!(cache.counts().pending_jobs, 0);
    assert_eq!(cache.counts().cpu_bytes, shared.bytes());
}
