use anyhow::Result;
use sop_world::{
    AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes, tile_sources::TileSources,
};
use std::{path::PathBuf, sync::Arc};
struct Local(PathBuf);
impl AssetSource for Local {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local synchronous read yielded"),
    }
}
fn assets() -> (Local, Arc<MapIndex>, Arc<TileSources>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let local = Local(path);
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(local.0.join("index.json")).unwrap()).unwrap());
    let source = Arc::new(immediate(TileSources::fetch(&local)).unwrap());
    (local, index, source)
}
#[test]
fn actual_native_2_2_cold_worker_wires_use_owned_real_ground_and_deck() {
    let (source, index, solids) = assets();
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 2))).unwrap();
    let missing = bytes
        .build_with_sources(index.clone(), Some(solids.clone()))
        .unwrap();
    assert!(
        matches!(missing.wires,Err(sop_world::native_wires::Error::UnreadyCoverage(p))if p[0] < -108.45)
    );
    let neighbor = immediate(TileBytes::fetch(&source, &index, TileId(1, 2)))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let weak = Arc::downgrade(&neighbor.world);
    let coverage = vec![
        sop_world::native_wires::Coverage::from_prepared(
            sop_world::streaming::Ticket {
                tile: TileId(1, 2),
                generation: 3,
            },
            &neighbor,
        )
        .unwrap(),
    ];
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 2))).unwrap();
    let tile = bytes
        .build_with_sources_and_coverage(index, Some(solids), &coverage, || false)
        .unwrap();
    let home = sop_world::native_wires::Coverage::from_prepared(
        sop_world::streaming::Ticket {
            tile: TileId(2, 2),
            generation: 5,
        },
        &missing,
    )
    .unwrap();
    let (_, index, sources) = assets(); // foreign index must refuse before any sampler query.
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 2))).unwrap();
    assert!(matches!(
        bytes.prepare_wires_for_existing_world(index, Some(sources), &home, &coverage, || false),
        Err(sop_world::native_wires::Error::Invalid(
            "home tile/index identity"
        ))
    ));
    let real_index = Arc::clone(&missing.world.index);
    let real_sources = Some(Arc::new(immediate(TileSources::fetch(&source)).unwrap()));
    let retry = bytes
        .prepare_wires_for_existing_world(real_index, real_sources, &home, &coverage, || false)
        .unwrap();
    assert!(retry.owns_world(&missing.world));
    assert!(matches!(
        missing.wires,
        Err(sop_world::native_wires::Error::UnreadyCoverage(_))
    ));
    let receipt = tile
        .wires
        .as_ref()
        .unwrap_or_else(|e| panic!("actual native2_2: {e}"));
    assert_eq!(receipt.profile(), "NativeKnown");
    assert_eq!(retry.geometry.wires, receipt.geometry.wires);
    assert_eq!(retry.geometry.poles, receipt.geometry.poles);
    assert_eq!(receipt.tile, TileId(2, 2));
    assert!(receipt.owns_world(&tile.world));
    assert!(!receipt.geometry.wires.is_empty());
    assert!(!receipt.geometry.poles.is_empty());
    assert!(receipt.work <= 100_000_000);
    eprintln!(
        "NativeKnown2_2 wires={} poles={} standing={} work={} retained={} staging={}",
        receipt.geometry.wires.len(),
        receipt.geometry.poles.len(),
        receipt.geometry.standing.len(),
        receipt.work,
        receipt.retained_bytes(),
        receipt.staging_bytes()
    );
    assert!(
        sop_world::native_wires::Coverage::from_prepared(
            sop_world::streaming::Ticket {
                tile: TileId(0, 0),
                generation: 3
            },
            &neighbor
        )
        .is_err()
    );
    assert_eq!(receipt.neighbors().len(), 1);
    assert_eq!(receipt.neighbors()[0], coverage[0].provenance());
    drop(coverage);
    drop(neighbor);
    assert!(
        weak.upgrade().is_none(),
        "baked wires must not retain neighbor World"
    );
    for p in &receipt.geometry.standing {
        assert_eq!(p.z, tile.world.ground(p.x, p.y));
    }
    assert!(receipt.geometry.wires.iter().all(|p| p[1].is_finite()));
    assert!(tile.cpu_budget_bytes > receipt.retained_bytes() + receipt.staging_bytes());
}
#[test]
fn actual_empty_tram_tile_and_missing_solid_manifest_are_distinct() {
    let (source, index, solids) = assets();
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 1))).unwrap();
    let tile = bytes
        .build_with_sources(index.clone(), Some(solids))
        .unwrap();
    assert!(tile.wires.as_ref().unwrap().geometry.is_empty());
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 2))).unwrap();
    let tile = bytes.build(index).unwrap();
    assert!(matches!(
        tile.wires,
        Err(sop_world::native_wires::Error::UnreadySolids)
    ));
    assert!(!tile.chunks.is_empty());
}
#[test]
fn cancellation_never_publishes_partial_cold_tile() {
    let (source, index, solids) = assets();
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 2))).unwrap();
    let calls = std::cell::Cell::new(0);
    assert!(
        bytes
            .build_with_sources_cancellable(index, Some(solids), || {
                calls.set(calls.get() + 1);
                calls.get() > 4
            })
            .is_err()
    );
    assert!(calls.get() > 4);
}

#[test]
fn foreign_neighbor_owner_is_refused_without_losing_real_coarse_tile() {
    let (source, index, solids) = assets();
    let foreign = Arc::new((*index).clone());
    let neighbor = immediate(TileBytes::fetch(&source, &foreign, TileId(1, 2)))
        .unwrap()
        .build(foreign)
        .unwrap();
    let coverage = vec![
        sop_world::native_wires::Coverage::from_prepared(
            sop_world::streaming::Ticket {
                tile: TileId(1, 2),
                generation: 1,
            },
            &neighbor,
        )
        .unwrap(),
    ];
    let tile = immediate(TileBytes::fetch(&source, &index, TileId(2, 2)))
        .unwrap()
        .build_with_sources_and_coverage(index, Some(solids), &coverage, || false)
        .unwrap();
    assert!(matches!(
        tile.wires,
        Err(sop_world::native_wires::Error::Invalid(
            "foreign/nonadjacent neighbor"
        ))
    ));
    assert!(!tile.chunks.is_empty());
}

#[test]
fn host_work_cap_refuses_before_calling_any_height_provider() {
    let (source, _, _) = assets();
    let raw = std::fs::read(source.0.join("tiles/2_2.json")).unwrap();
    let source = sop_world::tram_wires::Source::decode(&raw, true, &[]).unwrap();
    let result = sop_world::tram_wires::prepare_with_work_limit(
        &source,
        |_, _| panic!("query after exhausted work"),
        |_, _| panic!("query after exhausted work"),
        || false,
        0,
    );
    assert!(matches!(
        result,
        Err(sop_world::tram_wires::Error::Limit("work"))
    ));
}

#[test]
fn existing_world_retry_refuses_changed_encoded_inputs_before_queries() {
    let (source, index, solids) = assets();
    let home = immediate(TileBytes::fetch(&source, &index, TileId(2, 2)))
        .unwrap()
        .build_with_sources(index.clone(), Some(solids.clone()))
        .unwrap();
    let snapshot = sop_world::native_wires::Coverage::from_prepared(
        sop_world::streaming::Ticket {
            tile: TileId(2, 2),
            generation: 1,
        },
        &home,
    )
    .unwrap();
    struct Changed<'a>(&'a Local);
    impl AssetSource for Changed<'_> {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            let mut b = self.0.read(p).await?;
            if p.contains(".height.bin") {
                b[0] ^= 1;
            }
            Ok(b)
        }
    }
    let changed = immediate(TileBytes::fetch(&Changed(&source), &index, TileId(2, 2))).unwrap();
    assert!(matches!(
        changed.prepare_wires_for_existing_world(index, Some(solids), &snapshot, &[], || false),
        Err(sop_world::native_wires::Error::Invalid(
            "home source digest"
        ))
    ));
    assert!(!home.chunks.is_empty());
}
