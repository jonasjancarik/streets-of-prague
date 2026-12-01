use super::*;
use crate::{
    AssetSource,
    physics_source::{Collector, Error, Kind, Limits, Provenance, Role},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
pub(super) struct Files(pub(super) PathBuf);
impl AssetSource for Files {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        crate::validate_path(path)?;
        let file = self.0.join(path);
        ensure!(
            std::fs::metadata(&file)?.len() <= crate::MAX_ASSET_BYTES as u64,
            "bridge fixture input cap"
        );
        Ok(std::fs::read(file)?)
    }
}
pub(super) fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture file source is immediate"),
    }
}
#[test]
fn actual_2_2_bridge_source_preserves_default_and_never_seals_partial_world() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let tile = crate::streaming::TileId(2, 2);
    let plain = ready(TileBytes::fetch(&files, &index, tile))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let world = plain.world.clone();
    assert!(matches!(plain.physics, Ok(None)));
    assert_eq!(world.tiles[0].metadata.structures.len(), 1);
    assert_eq!(world.tiles[0].metadata.structures[0].level, 1);
    let baseline = world.bridge_mesh(None).unwrap();
    let mut capture = Collector::new(
        index.clone(),
        tile,
        plain.source_digest,
        world.bounds,
        Limits {
            vertices: 262_144,
            triangles: 262_144,
            bytes: 32 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let mut counts = [0usize; 2];
    let mesh = world
        .bridge_mesh_with_source(&mut |level, part, tri| {
            assert_eq!(level, 1);
            let (kind, provenance, slot) = match part {
                crate::bridges::Part::Deck => (Kind::BridgeDeck, Provenance::BridgeDeck, 0),
                crate::bridges::Part::Wall => (Kind::BridgeWall, Provenance::BridgeWall, 1),
            };
            capture.triangle(kind, provenance, level, Role::Solid, tri)?;
            counts[slot] += 1;
            Ok(())
        })
        .unwrap();
    assert!(counts.into_iter().all(|n| n > 0));
    assert_eq!(
        bytemuck::cast_slice::<crate::Vertex, u8>(&mesh.vertices),
        bytemuck::cast_slice::<crate::Vertex, u8>(&baseline.vertices)
    );
    assert_eq!(mesh.double_sided, baseline.double_sided);
    assert!(mesh.render_roles.is_empty() && baseline.render_roles.is_empty());
    assert!(mesh.materials.is_empty() && mesh.visibility.is_empty());
    assert_eq!(mesh.vertices.len() / 3, world.structure_triangles);
    assert_eq!(counts.iter().sum::<usize>(), mesh.vertices.len() / 3);
    capture.complete(Kind::BridgeDeck).unwrap();
    capture.complete(Kind::BridgeWall).unwrap();
    let stats = capture.observed_stats();
    let shape = stats.vertices * 48 + stats.triangles * 256 + stats.layers * 4096;
    let converted = stats.vertices * 24 + stats.triangles * 12;
    eprintln!(
        "actual2_2 bridge ONLY counts={counts:?} stats={stats:?} prospectiveShape={shape} converted={converted} HomePlusBridgeShape={} (other2_2 producers still missing)",
        33_213_472 + shape
    );
    assert!(matches!(
        capture.finish(world),
        Err(Error::Missing(Kind::Terrain))
    ));
}
#[test]
fn actual_2_2_whole_capture_preserves_typed_geometry_refusal() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let full = ready(TileBytes::fetch(
        &files,
        &index,
        crate::streaming::TileId(2, 2),
    ))
    .unwrap()
    .build_r1(index, None, None, || false);
    let error = format!(
        "{:#}",
        full.err().expect("whole tile cannot be partially admitted")
    );
    eprintln!("actual2_2 bounded full capture refusal: {error}");
    assert!(error.contains("Limit(\"geometry\")"));
    assert!(error.contains("vertices: 262143") && error.contains("triangles: 87381"));
    assert!(
        !error.contains("coverage 26"),
        "the mask construction work must remain bounded"
    );
}
