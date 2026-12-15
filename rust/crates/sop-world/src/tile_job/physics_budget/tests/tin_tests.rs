use super::*;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
#[test]
fn actual_praha_collision_partitions() {
    use crate::physics_source::{Layer, Provenance::*};
    fn moments(layer: &Layer) -> [f64; 7] {
        let mut sum = [0.; 7];
        for tri in layer.triangles() {
            let [p,q,r] = tri.map(|k| layer.positions()[k as usize]);
            let a = [0,1,2].map(|i| q[i]-p[i]);
            let b = [0,1,2].map(|i| r[i]-p[i]);
            let normal = [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
            let area = 0.5 * normal.iter().map(|x| x*x).sum::<f64>().sqrt();
            sum[0] += area;
            for i in 0..3 {
                sum[1+i] += normal[i] * 0.5;
                sum[4+i] += area * (p[i]+q[i]+r[i]) / 3.;
            }
        }
        sum
    }

    // Only the historical byte calculation predates OSM and the split of
    // bridge parapets from StepWall. Compare both complete meshes below.
    fn historical_bytes(layers: &[Layer]) -> (usize,usize) {
        let mut walls = std::collections::HashSet::new();
        let (mut vertices, mut triangles, mut count) = (0,0,0);
        let mut frame = None;
        for layer in layers {
            if layer.provenance() == OsmBuilding { continue; }
            triangles += layer.triangles().len();
            if matches!(layer.provenance(), StepWall | BridgeGroundParapet) {
                let key = (layer.level(),layer.origin());
                assert_eq!(*frame.get_or_insert(key),key);
                walls.extend(layer.positions().iter().map(|p| p.map(f64::to_bits)));
            } else {
                vertices += layer.positions().len();
                count += 1;
            }
        }
        vertices += walls.len();
        count += usize::from(frame.is_some());
        (48*vertices + 256*triangles + 4096*count, 24*vertices + 12*triangles)
    }

    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut charges = Vec::new();
    for id in [TileId(52,61),TileId(52,62),TileId(51,61),TileId(51,60),TileId(52,60),TileId(51,62)] {
        let build = || ready(TileBytes::fetch(&files,&index,id)).unwrap()
            .build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let current = build();
        let old = crate::stair_ground::with_unbounded_planes(build);
        let a = current.physics.as_ref().unwrap().as_ref().unwrap().layers();
        let b = old.physics.as_ref().unwrap().as_ref().unwrap().layers();
        assert_eq!(a.len(),b.len());
        charges.push(historical_bytes(b));
        for (x,y) in a.iter().zip(b) {
            let identity = |l: &Layer| (l.kind(),l.provenance(),l.role(),l.level(),l.origin(),l.degenerate_triangles());
            assert_eq!(identity(x),identity(y));
            if matches!(x.provenance(),TerrainTin | RoadDrape) {
                let expected = moments(y);
                for (i,(v,w)) in moments(x).into_iter().zip(expected).enumerate() {
                    let tolerance = if i < 4 {1e-10} else {1e-8};
                    assert!((v-w).abs() <= tolerance * expected[0].max(1.),
                        "{id:?} {:?} moment {i}: {v} vs {w}",x.provenance());
                }
            } else {
                assert!(x.positions()==y.positions() && x.triangles()==y.triangles(),"{id:?} {:?}",x.provenance());
            }
        }
    }
    assert_eq!(charges[0].0, 32_441_888);
    assert_eq!(charges[0].0 + charges[1].0, 68_137_456);
    assert!(charges[0].0 + charges[1].0 > 63*1024*1024);
    assert_eq!(charges[2], (33_548_608,3_724_704));
}
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate actual source"),
    }
}
#[test]
fn actual_praha_tin_capture_is_complete_and_keeps_real_bridge_levels() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .build_r1(index.clone(), Some(sources.clone()), None, || false)
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    source
        .check_world(&index, &tile.world, TileId(52, 61), tile.source_digest)
        .unwrap();
    use crate::physics_source::{Coverage, Kind, Provenance};
    for kind in Kind::ALL {
        assert_ne!(source.coverage(kind), Coverage::Missing);
    }
    assert_eq!(source.coverage(Kind::BridgeDeck), Coverage::Complete);
    assert_eq!(source.coverage(Kind::BridgeWall), Coverage::Complete);
    assert_eq!(source.coverage(Kind::TunnelFloor), Coverage::SourceAbsent);
    assert!(
        source
            .layers()
            .iter()
            .any(|l| l.kind() == Kind::Terrain && l.provenance() == Provenance::TerrainTin)
    );
    assert!(
        source
            .layers()
            .iter()
            .filter(|l| matches!(l.kind(), Kind::BridgeDeck | Kind::BridgeWall))
            .all(|l| l.level() == 1)
    );
    assert!(tile.cpu_budget_bytes <= RETAINED_BYTES);
    // Same authentic TIN/map/full family, with render spacing requested. The
    // f64 physical recipe, bridge levels and base support never depend on it.
    for fine in [1.,2.,4.] {
    let next=ready(TileBytes::fetch(&files,&index,TileId(52,61))).unwrap()
        .with_ground_spacing(crate::ground_quality::Spacing{fine,flat:8.}).unwrap()
        .build_r1(index.clone(),Some(sources.clone()),None,||false).unwrap();
    assert!(source.same_geometry(next.physics.as_ref().unwrap().as_ref().unwrap()));
    assert_eq!(next.world.render_spacing,Some(crate::ground_quality::Spacing{fine,flat:8.}));
    assert_eq!(tile.world.ground(-4191.7087,2248.0277).to_bits(),next.world.ground(-4191.7087,2248.0277).to_bits());
    assert!(next.cpu_budget_bytes<=RETAINED_BYTES);
    eprintln!("Praha52_61 render{fine} CPU={} mesh_vertices={} physical_unchanged=true",next.cpu_budget_bytes,next.world.mesh.vertices.len());
    }
    // The real optional neighbor reached by this same live spacing request.
    // Its clipped seed has more raw corners than the unique vertex cap; exact
    // indexed admission uses the existing independent index/vertex limits.
    let neighbor=ready(TileBytes::fetch(&files,&index,TileId(53,61))).unwrap()
        .build_r1(index.clone(),Some(sources.clone()),None,||false).unwrap();
    let original=neighbor.physics.as_ref().unwrap().as_ref().unwrap();
    for fine in [1.,2.,4.]{
        let next=ready(TileBytes::fetch(&files,&index,TileId(53,61))).unwrap()
            .with_ground_spacing(crate::ground_quality::Spacing{fine,flat:8.}).unwrap()
            .build_r1(index.clone(),Some(sources.clone()),None,||false).unwrap();
        assert!(original.same_geometry(next.physics.as_ref().unwrap().as_ref().unwrap()),"actual53_61 ordered physical Source changed");
        assert_eq!(next.world.render_spacing,Some(crate::ground_quality::Spacing{fine,flat:8.}));
        assert!(next.cpu_budget_bytes<=RETAINED_BYTES);
        eprintln!("Praha53_61 render{fine} CPU={} chunks={} physical_unchanged=true",next.cpu_budget_bytes,next.chunks.len());
    }
    eprintln!(
        "Praha52_61 CPU={} GPU={} IR={:?} support={}",
        tile.cpu_budget_bytes,
        tile.chunks
            .iter()
            .map(crate::chunks::Chunk::bytes)
            .sum::<usize>(),
        source.stats(),
        tile.world.ground(-4191.7087, 2248.0277)
    );
    let packet=tile.cpu_budget_bytes;let world=Arc::clone(&tile.world);let weak=Arc::downgrade(&world);drop(tile);
    crate::bounded::weather_projection::check_actual_world(Arc::try_unwrap(world).ok().expect("actual TIN weather World has no packet aliases"),packet);
    assert!(weak.upgrade().is_none(),"weather projection retained a heavy TIN World");
}

#[test]
fn declared_tin_and_tunnel_require_actual_supported_inputs() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap();
    let tile = TileMetadata::decode(
        &ready(files.read("tiles/52_61.json")).unwrap(),
        &index,
        52,
        61,
    )
    .unwrap();
    let bytes = ready(files.read("tiles/52_61.tin.bin.gz")).unwrap();
    assert!(tin(Some(&bytes), &tile, &index,crate::ground_work::Profile::Shared).unwrap().is_some());
    assert!(
        tin(None, &tile, &index,crate::ground_work::Profile::Shared)
            .unwrap_err()
            .to_string()
            .contains("missing")
    );
    assert!(tin(Some(&[0; 44]), &tile, &index,crate::ground_work::Profile::Shared).is_err());
    assert!(tin(Some(&vec![0; READ_BYTES + 1]), &tile, &index,crate::ground_work::Profile::Shared).is_err());
    let tunnel = TileMetadata::decode(
        &ready(files.read("tiles/51_61.json")).unwrap(),
        &index,
        51,
        61,
    )
    .unwrap();
    let bytes = ready(files.read("tiles/51_61.levels.bin.gz")).unwrap();
    assert!(levels(Some(&bytes), &tunnel, &index).unwrap().is_some());
    assert!(levels(None, &tunnel, &index).is_err());
}

#[test]
fn actual_western_tin_tunnel_capture_keeps_upper_ground_and_declared_floor() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(51, 61)))
        .unwrap()
        .build_r1(index.clone(), Some(sources), None, || false)
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    use crate::physics_source::{Coverage, Kind, Role};
    for kind in Kind::ALL {
        assert_ne!(source.coverage(kind), Coverage::Missing);
    }
    for kind in [Kind::TunnelFloor, Kind::TunnelWall, Kind::TunnelRoof] {
        assert_eq!(source.coverage(kind), Coverage::Complete);
        assert!(
            source
                .layers()
                .iter()
                .any(|l| l.kind() == kind && !l.triangles().is_empty())
        );
        assert!(
            source
                .layers()
                .iter()
                .filter(|l| l.kind() == kind)
                .all(|l| l.level() == -1 && l.role() == Role::Solid)
        );
    }
    assert!(
        source
            .layers()
            .iter()
            .any(|l| l.kind() == Kind::Terrain && l.level() == 0 && l.role() == Role::Solid)
    );
    let p = [-4482.18, 2348.42];
    let upper = tile.world.ground(p[0], p[1]);
    let lower = tile.world.raw_level_height(p[0], p[1], -1);
    assert!(
        upper - lower > 3. && upper - lower < 5.,
        "actual upper ground/floor distinction was lost"
    );
    assert!(
        tile.chunks.iter().any(|c| c.visibility.earth_bore),
        "captured ground lost Source underground-camera visibility"
    );
    eprintln!(
        "Western51_61 CPU={} GPU={} IR={:?} support_upper={upper} support_floor={lower}",
        tile.cpu_budget_bytes,
        tile.chunks
            .iter()
            .map(crate::chunks::Chunk::bytes)
            .sum::<usize>(),
        source.stats()
    );
    for l in source.layers() {
        eprintln!(
            "Western layer {:?} level={} v={} t={}",
            l.kind(),
            l.level(),
            l.positions().len(),
            l.triangles().len()
        );
    }
    // Actual short ends of BOTH authored bores. This diagnoses the existing
    // Source support transition/NativeKnown clearance, not a forced body level
    // or an ordinary-control/gameplay traversal claim.
    for (bore, poly) in tile.world.tiles[0].metadata.structures[0]
        .polys
        .iter()
        .enumerate()
    {
        let ring = &poly[0];
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            let d = (b[0] - a[0]).hypot(b[1] - a[1]);
            if d > 10. {
                continue;
            }
            let normal = [-(b[1] - a[1]) / d, (b[0] - a[0]) / d]; // actual clockwise rings: outward left
            for f in [0.2, 0.5, 0.8] {
                let center = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                let mut support = sop_core::support::Support::default();
                let mut entered = false;
                let mut blocked = false;
                let mut previous: Option<f64> = None;
                for step in 0..=48 {
                    let offset = 1.5 - step as f64 * 0.125;
                    let p = [
                        center[0] + normal[0] * offset,
                        center[1] + normal[1] * offset,
                    ];
                    let level = support.track(&tile.world, p[0], p[1]);
                    let h = support.height.unwrap();
                    entered |= level == -1;
                    blocked |= tile.world.cell_at(p[0], p[1], level, h) != 0;
                    if let Some(old) = previous {
                        blocked |= (h - old).abs() > 1.5;
                    }
                    previous = Some(h);
                }
                eprintln!(
                    "Western portal bore={bore} end={i} fraction={f} center={center:?} entered={entered} blocked={blocked} final_level={:?}",
                    support.level
                );
            }
        }
    }
}
