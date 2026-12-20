#[path = "../src/native_mission_route.rs"]
mod native_mission_route;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
use native_mission_route::{Reply, query};
use navigation::Navigation;
use sop_core::routing::Driver;
use sop_world::{
    HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
    navigation::Input,
    streaming::{Budget, Cache, Coverage, Demand, TileId},
    tile_job::PreparedTile,
};
use std::sync::Arc;

#[test]
fn actual_failed_fare_corridor_uses_metadata_without_world_or_population() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    let from = [-4373.75_f64, 2443.97_f64];
    let goal = [-3314.47, 1871.];
    let samples = ((goal[0] - from[0]).hypot(goal[1] - from[1]) / 125.).ceil() as usize;
    let mut nearby = sop_world::streaming::NearbyTiles::new(4096).unwrap();
    let mut wanted = std::collections::BTreeSet::new();
    for i in 0..=samples {
        let t = i as f64 / samples as f64;
        coverage
            .around(
                [
                    from[0] + t * (goal[0] - from[0]),
                    from[1] + t * (goal[1] - from[1]),
                ],
                500.,
                &mut nearby,
            )
            .unwrap();
        wanted.extend(nearby.entries().iter().map(|(_, tile)| *tile));
    }
    assert!(wanted.len() <= 128);
    let wanted = wanted.into_iter().collect::<Vec<_>>();
    let mut navigation = Navigation::default();
    navigation
        .reconcile_metadata(index.clone(), 1, &wanted)
        .unwrap();
    let mut largest_read = 0;
    while let Some(work) = navigation.next_metadata_work().unwrap() {
        let raw = std::fs::read(root.join(work.path())).unwrap();
        largest_read = largest_read.max(raw.len());
        assert!(raw.len() <= work.read_limit());
        assert_eq!(
            navigation.complete_metadata(work.prepare(raw)).unwrap(),
            navigation::MetadataCompletion::Installed
        );
    }
    assert!(
        navigation.metadata_ready(),
        "{}",
        navigation.metadata_status()
    );
    assert_eq!(navigation.status()["world_tiles"], 0);
    let reply = query(
        &navigation,
        &coverage,
        Driver {
            x: from[0],
            y: from[1],
            h: 0.,
        },
        goal,
    );
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["state"], "ready", "{json}");
    assert_eq!(json["reached"], true, "{json}");
    eprintln!(
        "actual fare metadata tiles={} max_read={} graph_bytes={} route_m={} route_edges={}",
        wanted.len(),
        largest_read,
        navigation.drive.budget().usage().bytes,
        json["length"],
        json["edges"].as_array().unwrap().len()
    );
    drop(reply);
    navigation.reconcile_metadata(index, 1, &[]).unwrap();
    assert!(navigation.drive.edges().is_empty() && navigation.walk.edges().is_empty());
    assert_eq!(
        navigation.drive.budget().usage().bytes,
        512 * 1024,
        "metadata table only after actual graph retirement"
    );
}
fn index() -> Arc<MapIndex> {
    Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"route","size":[500,250],"origin":[0,0],"tile":250,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap())
}
fn tile(index: Arc<MapIndex>, id: TileId, connected: bool) -> PreparedTile {
    let x = id.0 as f64 * 250.;
    let metadata_bytes = serde_json::json!({"i":id.0,"j":0,"box":[x,0.,x+250.,250.]}).to_string();
    let metadata = TileMetadata::decode(metadata_bytes.as_bytes(), &index, id.0, 0).unwrap();
    let raw = if id.0 == 0 {
        serde_json::json!({"id":"first","u":"a","v":"b","hw":"residential","pts":[[20,50],[250,50]],"width":4,"oneway":true})
    } else {
        serde_json::json!({"id":"second","u":if connected{"b"}else{"other"},"v":"c","hw":"residential","pts":[[250,50],[480,50]],"width":4,"oneway":true})
    };
    let world = World::streamed_tile(
        index,
        Tile {
            metadata,
            grid: HeightGrid {
                n: 2,
                step: 250.,
                heights: vec![0.; 4],
                labels: None,
            },
        },
        Mesh::default(),
        0,
        0,
    )
    .unwrap();
    let world_pin = sop_world::tile_job::WorldPin::prepare(&world, metadata_bytes.len()).unwrap();
    PreparedTile {
        close:Arc::new(Vec::new()),
        shell: Ok(None),
        shell_requested: false,ground_relief: Ok(None),
        deferred_land:None,land_use:Ok(None),mapped_fences:Ok(None),static_tram:Ok(None),lamp_rails:Ok(None),chimney_smoke:None,
        world: Arc::new(world),
        world_pin,
        bins: Ok(None),
            benches:Ok(None),
        physics: Ok(None),
        bin_catalogue: None,
        source_digest: [0; 32],
        chunks: Arc::new(vec![]),
        facades: None,
        facade_chunks: vec![],
        facade_error: None,
        navigation: Ok(Input {
            drive: vec![serde_json::from_value(raw).unwrap()],
            walk: vec![],
        }),
        parking: Err("route-only fixture".into()),
        sound: Err("route-only fixture".into()),
        wires: Err(sop_world::native_wires::Error::UnreadySolids),
        source_context: None,
        cpu_budget_bytes: 1,
        encoded_bytes: 1,
    }
}
fn setup(second: bool, connected: bool) -> (Navigation, Coverage, Cache<PreparedTile>) {
    let index = index();
    let coverage = Coverage::new(&index);
    let mut cache = Cache::new(Budget {
        tiles: 2,
        jobs: 2,
        cpu_bytes: 1024,
        gpu_bytes: 1024,
    })
    .unwrap();
    cache
        .reconcile((0..2).map(|i| Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(i, 0),
            priority: i as u64,
            required: true,
        }))
        .unwrap();
    let mut nav = Navigation::default();
    for ticket in cache.requests() {
        if ticket.tile.0 == 0 || second {
            assert!(cache.finish(ticket, Ok((tile(index.clone(), ticket.tile, connected), 1))));
            nav.queue(ticket);
            nav.install_next(&cache);
        }
    }
    (nav, coverage, cache)
}
#[test]
fn actual_missing_receipt_never_becomes_empty_or_partial_directions() {
    let (nav, coverage, _cache) = setup(false, true);
    let before = nav.drive.budget().usage();
    let reply = query(
        &nav,
        &coverage,
        Driver {
            x: 30.,
            y: 50.,
            h: 0.,
        },
        [450., 50.],
    );
    assert!(matches!(
        reply,
        Reply::Missing {
            tile: TileId(1, 0),
            point: [450., 50.],
            ..
        }
    ));
    assert_eq!(nav.drive.budget().usage().bytes, before.bytes);
}
#[test]
fn complete_route_keeps_source_geometry_revision_and_returns_every_lease() {
    let (nav, coverage, _cache) = setup(true, true);
    let before = nav.drive.budget().usage();
    let revision = nav.revision();
    let reply = query(
        &nav,
        &coverage,
        Driver {
            x: 30.,
            y: 50.,
            h: 0.,
        },
        [450., 50.],
    );
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["state"], "ready");
    assert_eq!(json["revision"], revision);
    assert_eq!(json["reached"], true);
    assert!(json["gap"].as_f64().unwrap() < 1e-8);
    assert_eq!(json["edges"][0]["id"], "first");
    assert_eq!(json["edges"][1]["id"], "second");
    assert_eq!(
        json["points"].as_array().unwrap().len(),
        json["levels"].as_array().unwrap().len()
    );
    assert!(nav.drive.budget().usage().bytes > before.bytes);
    drop(reply);
    assert_eq!(nav.drive.budget().usage().bytes, before.bytes);
    assert_eq!(nav.status()["revision"], revision);
}
#[test]
fn source_partial_outside_and_no_start_are_distinct_and_bounded() {
    let (nav, coverage, _cache) = setup(true, false);
    let reply = query(
        &nav,
        &coverage,
        Driver {
            x: 30.,
            y: 50.,
            h: 0.,
        },
        [450., 50.],
    );
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["state"], "ready");
    assert_eq!(json["reached"], false);
    assert!(json["gap"].as_f64().unwrap() > 90.);
    drop(reply);
    assert!(matches!(
        query(
            &nav,
            &coverage,
            Driver {
                x: 30.,
                y: 50.,
                h: 0.
            },
            [550., 50.]
        ),
        Reply::Outside { .. }
    ));
    assert!(matches!(
        query(
            &nav,
            &coverage,
            Driver {
                x: 30.,
                y: 230.,
                h: 0.
            },
            [450., 50.]
        ),
        Reply::NoRoute { .. }
    ));
    assert!(matches!(
        query(
            &nav,
            &coverage,
            Driver {
                x: 30.,
                y: 50.,
                h: 0.
            },
            [f64::NAN, 50.]
        ),
        Reply::Error {
            kind: "invalid",
            ..
        }
    ));
}
