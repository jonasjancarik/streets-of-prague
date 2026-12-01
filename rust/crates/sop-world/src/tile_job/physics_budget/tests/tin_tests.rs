use super::*;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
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
    let source = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(52, 61)))
        .unwrap()
        .build_r1(index.clone(), Some(source), None, || false)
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
    assert!(tin(Some(&bytes), &tile, &index).unwrap().is_some());
    assert!(
        tin(None, &tile, &index)
            .unwrap_err()
            .to_string()
            .contains("missing")
    );
    assert!(tin(Some(&[0; 44]), &tile, &index).is_err());
    assert!(tin(Some(&vec![0; READ_BYTES + 1]), &tile, &index).is_err());
    let tunnel = TileMetadata::decode(
        &ready(files.read("tiles/51_61.json")).unwrap(),
        &index,
        51,
        61,
    )
    .unwrap();
    let bytes = ready(files.read("tiles/51_61.levels.bin.gz")).unwrap();
    assert!(
        levels(Some(&bytes), &tunnel, &index)
            .unwrap_err()
            .to_string()
            .contains("tunnel")
    );
}
