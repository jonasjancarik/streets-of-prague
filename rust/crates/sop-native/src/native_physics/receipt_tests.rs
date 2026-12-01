// Explicit primitive World fixture; no Prague producer completeness claim.
fn primitive_source() -> sop_world::physics_source::Prepared {
    use sop_world::{
        HeightGrid, Mesh, TileMetadata,
        bounded::Tile,
        physics_source::{Collector, Kind, Provenance, Role},
    };
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-cooker-fixture","built":"primitive","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":3,"step":10}}"#).unwrap());
    let world = Arc::new(
        World::streamed_tile(
            index.clone(),
            Tile {
                metadata: TileMetadata::decode(br#"{"i":0,"j":0,"box":[0,0,20,20]}"#, &index, 0, 0)
                    .unwrap(),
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
    );
    let mut source = Collector::new(
        index,
        TileId(0, 0),
        [7; 32],
        world.bounds,
        Default::default(),
    )
    .unwrap();
    let triangles = [
        [[0., 0., 2.5], [20., 0., 2.5], [0., 20., 2.5]],
        [[20., 0., 2.5], [20., 20., 2.5], [0., 20., 2.5]],
    ];
    for t in triangles {
        source
            .triangle(Kind::Terrain, Provenance::TerrainLattice, 0, Role::Solid, t)
            .unwrap();
    }
    source.complete(Kind::Terrain).unwrap();
    source
        .triangle(
            Kind::Road,
            Provenance::RoadDrape,
            0,
            Role::RoadOverlayTerrain,
            triangles[0],
        )
        .unwrap();
    source.complete(Kind::Road).unwrap();
    for kind in Kind::ALL {
        if kind != Kind::Terrain && kind != Kind::Road {
            source.absent(kind).unwrap();
        }
    }
    source.finish(world).unwrap()
}
#[test]
fn sealed_source_cooking_is_bounded_and_install_is_map_owned() {
    let source = primitive_source();
    assert!(matches!(
        Cooked::prepare(&source, CookLimits::default(), || true),
        Err(CookError::Cancelled)
    ));
    assert!(matches!(
        Cooked::prepare(
            &source,
            CookLimits {
                triangles: 0,
                ..Default::default()
            },
            || false
        ),
        Err(CookError::Limit)
    ));
    let cooked = Cooked::prepare(&source, CookLimits::default(), || false).unwrap();
    assert_eq!(cooked.stats().triangles, 2);
    assert_eq!(cooked.stats().overlap_triangles, 1);
    assert_eq!(cooked.colliders.len(), 1);
    let mesh = cooked.colliders[0].shape().as_trimesh().unwrap();
    assert_eq!(mesh.vertices()[0].to_array(), [0., 2.5, -0.]);
    let mut foreign = scene();
    let ticket = Ticket {
        tile: TileId(0, 0),
        generation: 1,
    };
    foreign.expect(1, ticket).unwrap();
    assert_eq!(foreign.install(1, ticket, cooked), Err(Error::ForeignMap));
    assert_eq!(foreign.status().chunks, 0);
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut owner = Scene::new(1, source.index().clone(), assets, Limits::default()).unwrap();
    owner.expect(1, ticket).unwrap();
    owner
        .install(
            1,
            ticket,
            Cooked::prepare(&source, CookLimits::default(), || false).unwrap(),
        )
        .unwrap();
    assert_eq!(owner.status().chunks, 1);
}
