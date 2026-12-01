use super::*;
use crate::{AssetSource, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context, Poll, Waker},
};
struct Files {
    root: PathBuf,
    missing_roads: bool,
}
impl AssetSource for Files {
    async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        crate::validate_path(path)?;
        let bytes = std::fs::read(self.root.join(path))?;
        if self.missing_roads && path == "tiles/2_1.json" {
            let mut value: serde_json::Value = serde_json::from_slice(&bytes)?;
            value.as_object_mut().unwrap().remove("roads");
            return Ok(serde_json::to_vec(&value)?);
        }
        Ok(bytes)
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture file source is immediate"),
    }
}
fn source(missing_roads: bool) -> (Files, Arc<MapIndex>) {
    let files = Files {
        root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"),
        missing_roads,
    };
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(files.root.join("index.json")).unwrap()).unwrap());
    (files, index)
}
#[test]
fn actual_2_1_capture_covers_all_authored_producers_and_keeps_default_unrequested() {
    let (files, index) = source(false);
    let old = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))
        .unwrap()
        .build(index.clone())
        .unwrap();
    assert!(matches!(old.physics, Ok(None)));
    let captured = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))
        .unwrap()
        .build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            true,
            || false,
        )
        .unwrap();
    let p = captured.physics.as_ref().unwrap().as_ref().unwrap();
    p.check_world(
        &index,
        &captured.world,
        TileId(2, 1),
        captured.source_digest,
    )
    .unwrap();
    for kind in Kind::ALL {
        assert_ne!(p.coverage(kind), Coverage::Missing);
    }
    for kind in [
        Kind::Terrain,
        Kind::Road,
        Kind::Kerb,
        Kind::StepWall,
        Kind::SurveyedStair,
        Kind::Building,
        Kind::Barrier,
    ] {
        assert_eq!(p.coverage(kind), Coverage::Complete);
        assert!(
            p.layers()
                .iter()
                .any(|l| l.kind() == kind && !l.triangles().is_empty()),
            "missing actual {kind:?}"
        );
    }
    for kind in [
        Kind::BridgeDeck,
        Kind::BridgeWall,
        Kind::TunnelFloor,
        Kind::TunnelWall,
        Kind::TunnelRoof,
    ] {
        assert_eq!(p.coverage(kind), Coverage::SourceAbsent);
    }
    assert!(captured.world.tiles[0].metadata.structures.is_empty());
    let k = kerbs::Prepared::prepare(&captured.world.tiles[0].metadata, || false).unwrap();
    let raster = k.raster.as_ref().unwrap();
    let mut lowered = 0;
    for [x, y] in [[80.6, -206.], [81.3, -214.2], [0., -180.], [60., -180.]] {
        let depth = raster.drop_at(x, y).unwrap();
        assert!(((old.world.ground(x, y) - captured.world.ground(x, y)) - depth).abs() < 1e-12);
        lowered += usize::from(depth > 0.);
    }
    assert!(lowered > 0);
    eprintln!(
        "actual 2_1 capture {:?}; CPU tile {} bytes",
        p.stats(),
        captured.cpu_budget_bytes
    );
}
#[test]
fn missing_effective_kerb_inputs_cannot_publish_empty_complete_physics() {
    let (files, index) = source(true);
    let p = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))
        .unwrap()
        .build_with_sources_and_coverage_and_bins_and_physics(index, None, &[], None, true, || {
            false
        })
        .unwrap();
    assert!(matches!(&p.physics,Err(e) if e.contains("roads and areas")));
    assert!(
        !p.chunks.is_empty(),
        "optional physics error must retain ordinary world output"
    );
}
#[test]
fn cancelled_actual_capture_never_publishes_a_partial_tile() {
    let (files, index) = source(false);
    let bytes = ready(TileBytes::fetch(&files, &index, TileId(2, 1))).unwrap();
    let polls = std::cell::Cell::new(0usize);
    let result = bytes.build_with_sources_and_coverage_and_bins_and_physics(
        index,
        None,
        &[],
        None,
        true,
        || {
            polls.set(polls.get() + 1);
            polls.get() > 50
        },
    );
    assert!(polls.get() > 50);
    assert!(result.is_err());
}
