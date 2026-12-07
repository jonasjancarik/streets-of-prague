use super::*;
use crate::{HeightGrid, Mesh, TileMetadata, bounded::Tile};
#[test]
fn exact_index_keeps_layer_bits_winding_and_raw_processing_bounds() {
    let w = world();
    let mut c = collector(&w, Limits::default())
        .with_indexed_vertices()
        .unwrap();
    let base = [[0., 0., 2.5], [20., 0., 2.5], [0., 20., 2.5]];
    let mut signed = base;
    signed[0][0] = -0.;
    let mut nearby = base;
    nearby[0][2] = f64::from_bits(2.5f64.to_bits() + 1);
    for tri in [base, base, signed, nearby] {
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            tri,
        )
        .unwrap();
    }
    c.triangle(Kind::Road, Provenance::RoadDrape, 0, Role::Solid, base)
        .unwrap();
    c.complete(Kind::Terrain).unwrap();
    c.complete(Kind::Road).unwrap();
    absent_rest(&mut c, &[Kind::Terrain, Kind::Road]);
    let p = c.finish(w).unwrap();
    assert_eq!(p.layers[0].positions.len(), 5);
    assert_eq!(p.layers[1].positions.len(), 3);
    assert_eq!(p.layers[0].triangles[0], p.layers[0].triangles[1]);
    assert_ne!(p.layers[0].triangles[0][0], p.layers[0].triangles[2][0]);
    assert_ne!(p.layers[0].triangles[0][0], p.layers[0].triangles[3][0]);
    assert_eq!(p.stats.processed_corners, 15);
    assert_eq!(p.stats.vertices, 8);
    assert!(p.stats.indexed_vertices);
}
#[test]
fn indexed_position_cap_does_not_remove_triangle_or_poison_guards() {
    let w = world();
    let mut c = collector(
        &w,
        Limits {
            vertices: 3,
            triangles: 2,
            ..Limits::default()
        },
    )
    .with_indexed_vertices()
    .unwrap();
    let tri = [[0., 0., 2.5], [20., 0., 2.5], [0., 20., 2.5]];
    for _ in 0..2 {
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            tri,
        )
        .unwrap();
    }
    assert_eq!(c.observed_stats().vertices, 3);
    assert_eq!(c.observed_stats().processed_corners, 6);
    assert!(matches!(
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            tri
        ),
        Err(Error::Limit("geometry"))
    ));
    assert!(c.finish(w).is_err());
}
#[test]
fn actual_clipped_ujezd_edge_bounds_use_the_index_extent() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(path.join("index.json")).unwrap()).unwrap());
    let row = index.tiles.iter().find(|t| t[0] == index.cols - 1).unwrap();
    let id = TileId(i32::try_from(row[0]).unwrap(), i32::try_from(row[1]).unwrap());
    let raw = std::fs::read(path.join(format!("tiles/{}_{}.json", id.0, id.1))).unwrap();
    let meta = TileMetadata::decode(&raw, &index, id.0, id.1).unwrap();
    assert!(meta.r#box[2] - meta.r#box[0] < index.tile);
    Collector::new(index.clone(), id, [1; 32], meta.r#box, Limits::default()).unwrap();
    let mut false_full = meta.r#box;
    false_full[2] = false_full[0] + index.tile;
    assert!(matches!(
        Collector::new(index, id, [1; 32], false_full, Limits::default()),
        Err(Error::Invalid(_))
    ));
}
fn world() -> Arc<World> {
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
    let metadata =
        TileMetadata::decode(br#"{"i":0,"j":0,"box":[0,0,20,20]}"#, &index, 0, 0).unwrap();
    Arc::new(
        World::streamed_tile(
            index,
            Tile {
                metadata,
                grid: HeightGrid {
                    n: 3,
                    step: 10.,
                    heights: vec![2.5; 9],
                    labels: None,
                },
            },
            Mesh::default(),
            0,
            0,
        )
        .unwrap(),
    )
}
fn collector<'a>(w: &Arc<World>, limits: Limits) -> Collector<'a> {
    Collector::new(w.index.clone(), TileId(0, 0), [7; 32], w.bounds, limits).unwrap()
}
fn terrain(c: &mut Collector<'_>) {
    for triangle in [
        [[0., 0., 2.5], [20., 0., 2.5], [0., 20., 2.5]],
        [[20., 0., 2.5], [20., 20., 2.5], [0., 20., 2.5]],
    ] {
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            triangle,
        )
        .unwrap();
    }
    c.complete(Kind::Terrain).unwrap();
}
fn absent_rest(c: &mut Collector<'_>, except: &[Kind]) {
    for kind in Kind::ALL {
        if kind != Kind::Terrain && !except.contains(&kind) {
            c.absent(kind).unwrap();
        }
    }
}
#[test]
fn bound_receipt_preserves_f64_layers_levels_winding_and_explicit_overlap() {
    let w = world();
    let mut c = collector(&w, Limits::default());
    terrain(&mut c);
    let points = [[1. + 1e-10, 2., 2.5], [3., 2., 2.5], [1., 4., 2.5]];
    c.triangle(
        Kind::Road,
        Provenance::RoadDrape,
        0,
        Role::RoadOverlayTerrain,
        points,
    )
    .unwrap();
    c.complete(Kind::Road).unwrap();
    c.triangle(
        Kind::TunnelFloor,
        Provenance::TunnelFloor,
        -2,
        Role::Solid,
        [[1., 2., -3.], [3., 2., -3.], [1., 4., -3.]],
    )
    .unwrap();
    c.complete(Kind::TunnelFloor).unwrap();
    c.triangle(
        Kind::BridgeDeck,
        Provenance::BridgeDeck,
        3,
        Role::Solid,
        [[1., 2., 8.], [3., 2., 8.], [1., 4., 8.]],
    )
    .unwrap();
    c.complete(Kind::BridgeDeck).unwrap();
    absent_rest(&mut c, &[Kind::Road, Kind::TunnelFloor, Kind::BridgeDeck]);
    let p = c.finish(w.clone()).unwrap();
    assert_eq!(p.layers().len(), 4);
    let road = &p.layers()[1];
    assert_eq!(road.positions(), &points);
    assert_eq!(road.triangles(), &[[0, 1, 2]]);
    assert_eq!(road.origin(), [0., 0., 0.]);
    assert_eq!(road.role(), Role::RoadOverlayTerrain);
    assert_eq!(p.layers()[2].level(), -2);
    assert_eq!(p.layers()[3].level(), 3);
    assert_eq!(p.stats().overlap_triangles, 1);
    assert!(p.stats().peak_bytes >= p.retained_bytes());
    assert!(Arc::ptr_eq(p.world(), &w));
    p.check_world(&w.index, &w, TileId(0, 0), [7; 32]).unwrap();
    assert_eq!(
        p.check_world(&w.index, &w, TileId(0, 0), [8; 32]),
        Err(Error::Identity)
    );
    let other = world();
    assert_eq!(
        p.check_world(&other.index, &other, TileId(0, 0), [7; 32]),
        Err(Error::Identity)
    );
}
#[test]
fn missing_poisoned_cancelled_and_wrong_origin_inputs_never_publish_partial_physics() {
    let w = world();
    let mut c = collector(&w, Limits::default());
    terrain(&mut c);
    assert!(matches!(
        c.finish(w.clone()),
        Err(Error::Missing(Kind::Road))
    ));
    let mut c = collector(&w, Limits::default());
    assert!(
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainTin,
            0,
            Role::Solid,
            [[0.; 3]; 3]
        )
        .is_err()
    );
    assert!(matches!(c.finish(w.clone()), Err(Error::Invalid(_))));
    let mut c = collector(
        &w,
        Limits {
            vertices: 2,
            ..Default::default()
        },
    );
    assert!(matches!(
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            [[0.; 3]; 3]
        ),
        Err(Error::Limit(_))
    ));
    assert!(matches!(c.finish(w.clone()), Err(Error::Limit(_))));
    let cancelled = std::cell::Cell::new(false);
    let check = || cancelled.get();
    let mut c = collector(&w, Limits::default()).with_cancellation(&check);
    cancelled.set(true);
    assert_eq!(c.complete(Kind::Terrain), Err(Error::Cancelled));
    cancelled.set(false);
    assert!(matches!(c.finish(w.clone()), Err(Error::Cancelled)));
    let mut c = collector(&w, Limits::default());
    assert!(
        c.triangle(
            Kind::BridgeDeck,
            Provenance::BridgeDeck,
            1,
            Role::RoadOverlayTerrain,
            [[0.; 3]; 3]
        )
        .is_err()
    );
    let mut c = collector(&w, Limits::default());
    assert!(
        c.triangle(
            Kind::Road,
            Provenance::RoadDrape,
            2,
            Role::RoadOverlayTerrain,
            [[0.; 3]; 3]
        )
        .is_err()
    );
    let mut c = collector(&w, Limits::default());
    let mut points = [[0.; 3]; 3];
    points[0][0] = f64::NAN;
    assert!(
        c.triangle(
            Kind::Terrain,
            Provenance::TerrainLattice,
            0,
            Role::Solid,
            points
        )
        .is_err()
    );
}
#[test]
fn actual_ujezd_pristine_ipr_is_not_facade_lod_and_does_not_certify_missing_support() {
    use crate::{AssetSource, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            crate::validate_path(path)?;
            Ok(std::fs::read(self.0.join(path))?)
        }
    }
    fn ready<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            Poll::Pending => panic!("fixture source must be synchronous"),
        }
    }
    let source =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(source.0.join("index.json")).unwrap()).unwrap());
    let id = TileId(2, 1);
    let built = ready(TileBytes::fetch(&source, &index, id))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let meta = &built.world.tiles[0].metadata;
    let counts = meta.ipr.as_ref().unwrap();
    let suffix = if index.gzip { ".gz" } else { "" };
    let bytes =
        crate::unpack(&std::fs::read(source.0.join(format!("tiles/2_1.ipr.bin{suffix}"))).unwrap())
            .unwrap();
    let original = Mesh::ipr(&bytes, [meta.r#box[0], meta.r#box[1]], counts).unwrap();
    let mut c = Collector::new(
        index,
        id,
        built.source_digest,
        meta.r#box,
        Limits::default(),
    )
    .unwrap();
    c.pristine_ipr(&bytes, counts).unwrap();
    assert_eq!(c.layers.len(), 1);
    let layer = &c.layers[0];
    assert_eq!(layer.triangles().len(), counts.triangles as usize);
    assert_eq!(layer.provenance(), Provenance::PristineIpr);
    for (p, v) in layer.positions().iter().zip(&original.vertices) {
        let render = [
            (p[0] + layer.origin()[0]) as f32,
            p[2] as f32,
            -((p[1] + layer.origin()[1]) as f32),
        ];
        assert_eq!(
            render, v.position,
            "raw cm geometry must match pristine decoder before f32 packing"
        );
    }
    for [x, y] in [[80.6, -206.], [81.3, -214.2]] {
        assert!(built.world.ground(x, y).is_finite());
    }
    assert!(
        !meta.flights.is_empty()
            && !meta.terraces.as_ref().unwrap().is_empty()
            && !meta.walls.is_empty()
    );
    assert!(matches!(
        c.finish(built.world),
        Err(Error::Missing(Kind::Terrain))
    ));
}

#[test]
fn tile_capture_item_profile_preserves_all_byte_work_and_shared_bounds() {
    let shared=Limits::tile_capture(crate::ground_work::Profile::Shared);
    assert_eq!((shared.layers,shared.vertices,shared.triangles,shared.bytes,shared.work),(128,262_144,262_144,32*1024*1024,32_000_000));
    #[cfg(not(target_arch="wasm32"))] {
        let native=Limits::tile_capture(crate::ground_work::Profile::NativeFullCityCache49);
        assert_eq!((native.layers,native.vertices,native.bytes,native.work),(shared.layers,shared.vertices,shared.bytes,shared.work));
        assert_eq!(native.triangles,Limits::default().triangles);
        assert!(native.triangles*std::mem::size_of::<[u32;3]>()<=native.bytes);
    }
}
